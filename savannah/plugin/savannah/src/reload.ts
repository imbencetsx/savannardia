import { call } from "ardia/browser";
import { command, notify } from "ardia/chrome";
import { message } from "ardia/extensions";
import { active, activeChanged, closed, list, updated } from "ardia/tabs";
import { openPage } from "./page.ts";
import { createReloads, intervals } from "./reloads.ts";
import type { TabState } from "./reloads.ts";
import { spoofClients } from "./spoof.ts";

/** Whether anything in the frame was changed by the person and not sent. Nothing can be before their first click or key. */
const TYPED = `(() => {
  if (!navigator.userActivation.hasBeenActive) return false;
  const actions = /^(button|submit|reset|image|hidden)$/;
  const changed = (field) => {
    if (field.isContentEditable) return !field.parentElement?.isContentEditable && field.textContent.trim() !== "";
    if (field instanceof HTMLTextAreaElement) return field.value !== field.defaultValue;
    if (field instanceof HTMLSelectElement) {
      const options = [...field.options];
      if (field.multiple) return options.some((option) => option.selected !== option.defaultSelected);
      const chosen = options.findLast((option) => option.defaultSelected);
      const first = field.size <= 1 ? options.find((option) => !option.disabled && !option.parentElement.disabled) : null;
      return field.selectedIndex !== (chosen?.index ?? first?.index ?? -1);
    }
    if (!(field instanceof HTMLInputElement) || actions.test(field.type)) return false;
    if (field.type === "checkbox" || field.type === "radio") return field.checked !== field.defaultChecked;
    if (field.type === "file") return field.files.length > 0;
    if (field.validity.badInput) return true;
    const fresh = document.createElement("input");
    fresh.type = field.type;
    for (const name of ["min", "max", "step", "multiple"]) {
      if (field.hasAttribute(name)) fresh.setAttribute(name, field.getAttribute(name));
    }
    fresh.value = field.defaultValue;
    return field.value !== fresh.value;
  };
  const search = (root) => [...root.querySelectorAll("*")]
    .some((element) => changed(element) || (element.shadowRoot && search(element.shadowRoot)));
  return search(document);
})()`;

async function typed(tab: string): Promise<boolean> {
  const page = await openPage(tab);
  try {
    const answers = await Promise.all((await page.frames(true)).map((frame) => frame.evaluate<boolean>(TYPED)));
    return answers.some(Boolean);
  } finally {
    page.close();
  }
}

export const reloads = createReloads({
  every(milliseconds, run) {
    const timer = setInterval(run, milliseconds);
    return () => clearInterval(timer);
  },
  tab: (id) => list().find((tab: TabState & { id: string }) => tab.id === id) ?? null,
  typed,
  reload: (id) => void call("tabs.reload", { tab: id }).catch((error: unknown) => console.error("couldn't reload", String(error))),
});

// menus.page shares one view across tabs.
let refresh: () => void = () => {};
export function watchMenu(notify: () => void) {
  refresh = notify;
}

export function startReload(): void {
  activeChanged.on(() => refresh());
  updated.on((tab) => { if (tab?.active) refresh(); });
  const say = (title: string, body: string) => void notify(title, body).catch(() => {});

  closed.on((tab: { id: string }) => reloads.set(tab.id, null));
  const choose = (choice: unknown) => {
    if (!intervals.some(([known]) => known === choice)) return;
    const tab = active();
    if (!tab || !/^(https?|file):/.test(tab.url)) return say("This page can't reload by itself", "Open a website first.");
    const minutes = choice === "off" ? null : Number(choice);
    const before = reloads.minutes(tab.id);
    reloads.set(tab.id, minutes);
    refresh();
    if (minutes) {
      const often = minutes === 1 ? "minute" : minutes === 60 ? "hour" : `${minutes} minutes`;
      say(`Reloading every ${often}`, "Not while the tab is asleep or has unsaved text.");
    } else if (before) say("Reloading stopped", "This tab no longer reloads by itself.");
  };
  command.on((event: { command: string }) => choose(/^savannah\.reload\.(\w+)$/.exec(event.command)?.[1]));
  // The page's menu on Linux (ext/menu.js).
  message.on(({ client, source, topic, payload }) => {
    if (topic === "reload-every" && source === "background" && spoofClients().some((ours) => ours.client === client)) choose(payload);
  });
}
