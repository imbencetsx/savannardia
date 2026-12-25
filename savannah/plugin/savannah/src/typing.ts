import { paths, writeText } from "ardia/fs";
import { command, notify } from "ardia/chrome";
import { readText } from "ardia/clipboard";
import { register } from "ardia/shortcuts";
import { active } from "ardia/tabs";
import { charactersOf, delayAfter, firstPress, keyFor } from "./keystrokes.ts";
import { openPage } from "./page.ts";
import type { Frame, Page } from "./page.ts";
import { TYPE_KEYS, TYPE_KEYS_IN_PAGE } from "./platform.ts";
import { spoofs } from "./schema.ts";
import type { Settings } from "./settings.ts";

/**
 * Finds the focused field and watches it. `next(key)` is asked before each character with the key it takes:
 * it says no once the person pressed another key, clicked, or left the field.
 */
const WATCH = `(() => {
  globalThis.savannahTyping?.stop();
  const focused = () => {
    let element = document.activeElement;
    while (element?.shadowRoot?.activeElement) element = element.shadowRoot.activeElement;
    return element;
  };
  const field = focused();
  const unwritable = /^(button|checkbox|radio|submit|reset|image|file|range|color|hidden)$/;
  const line = field instanceof HTMLInputElement;
  const writable = field?.isContentEditable
    || ((line ? !unwritable.test(field.type) : field instanceof HTMLTextAreaElement) && !field.disabled && !field.readOnly);
  const inFront = document.hasFocus();
  const watching = new AbortController();
  const options = { capture: true, passive: true, signal: watching.signal };
  let expected = null;
  let stopped = false;
  addEventListener("keydown", (event) => {
    if (!event.isTrusted || /^(Shift|Control|Alt|Meta|CapsLock|Fn)$/.test(event.key)) return;
    // Type Clipboard itself, which Ardia handles.
    if (${TYPE_KEYS_IN_PAGE}) return;
    if (event.key === expected) expected = null;
    else stopped = true;
  }, options);
  addEventListener("mousedown", (event) => event.isTrusted && (stopped = true), options);
  globalThis.savannahTyping = {
    stop: () => watching.abort(),
    next(key) {
      expected = key;
      return !stopped && field.isConnected && focused() === field && !field.disabled && !field.readOnly
        && (!inFront || document.hasFocus());
    },
  };
  return { field: writable ? (line ? "line" : "text") : null, inFront };
})()`;

type Watched = { frame: Frame; field: "line" | "text" | null; inFront: boolean };

async function watchField(page: Page): Promise<{ all: Watched[]; field: Watched | undefined }> {
  for (const everywhere of [false, true]) {
    const all = await Promise.all(
      (await page.frames(everywhere)).map(async (frame) => ({ frame, ...(await frame.evaluate<Omit<Watched, "frame">>(WATCH)) })),
    );
    const writable = all.filter((each) => each.field);
    const field = writable.find((each) => each.inFront) ?? writable[0];
    if (field || everywhere) return { all, field };
  }
  return { all: [], field: undefined };
}

export function startTyping(settings: Settings): void {
  const first = firstPress(Date.now);
  let stop: (() => void) | null = null;

  const say = (title: string, body: string) => void notify(title, body).catch(() => {});

  async function type(tab: string, text: string, isStopped: () => boolean) {
    const page = await openPage(tab);
    let watched: Watched[] = [];
    try {
      page.onGone(() => stop?.());
      const { all, field } = await watchField(page);
      watched = all;
      if (!field) return say("No text field is selected", "Click the field to type in, then try again.");
      for (const raw of charactersOf(text)) {
        const character = raw === "\n" && field.field === "line" ? " " : raw;
        const key = keyFor(character);
        const asked = `savannahTyping.next(${JSON.stringify(key?.key ?? null)})`;
        if (isStopped() || !(await field.frame.evaluate(asked)) || isStopped()) return;
        if (key) {
          const press = {
            key: key.key,
            code: key.code,
            windowsVirtualKeyCode: key.keyCode,
            modifiers: key.shift ? 8 : 0,
          };
          await page.send("Input.dispatchKeyEvent", { type: "keyDown", ...press, text: key.text });
          await page.send("Input.dispatchKeyEvent", { type: "keyUp", ...press });
        } else {
          await page.send("Input.insertText", { text: character });
        }
        await new Promise((resolve) => setTimeout(resolve, delayAfter(character, settings.get().typing.speed)));
      }
    } finally {
      await Promise.all(watched.map(({ frame }) => frame.evaluate("savannahTyping.stop()").catch(() => {})));
      page.close();
    }
  }

  async function toggle() {
    if (!first()) return;
    if (stop) return stop();
    const tab = active();
    if (!tab || !spoofs(settings.get(), tab.url)) {
      return say("Spoof Mode is off here", "Type Clipboard works on websites with Spoof Mode on.");
    }
    let stopped = false;
    const mine = () => {
      stopped = true;
      if (stop === mine) stop = null;
    };
    stop = mine;
    try {
      const text = await readText();
      if (text) await type(tab.id, text, () => stopped);
      else say("Nothing to type", "The clipboard has no text.");
    } catch (error) {
      console.error("typing stopped", String(error));
      if (!stopped) say("Typing stopped", "The page changed or can't be typed in.");
    } finally {
      mine();
    }
  }

  const notes: string[] = [`home ${paths().homeDir} keys ${TYPE_KEYS.join(" ")}`];
  const note = (line: string) => { notes.push(line); void writeText(`${paths().dataDir}/typing-notes.txt`, notes.join("\n")).catch((e: unknown) => console.error(String(e))); };
  for (const keys of [...TYPE_KEYS, "ctrl-shift-y", "ctrl-shift-9", "ctrl-cmd-a"]) register("savannah.typeClipboard", keys).then(() => note(`registered ${keys}`), (error: unknown) => note(`refused ${keys}: ${String(error)}`));
  command.on((event: { command: string }) => {
    note(`command ${event.command}`);
    if (event.command === "savannah.typeClipboard") void toggle();
  });
}
