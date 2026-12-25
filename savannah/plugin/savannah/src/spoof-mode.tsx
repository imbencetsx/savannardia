import type { ViewContext } from "ardia/ui";
import { send, message } from "ardia/extensions";
import { TextInput } from "ardia/widgets";
import { Group, Row, useControls } from "./controls.tsx";
import { TYPE_KEYS_SHOWN, onMac, onWindows } from "./platform.ts";
import { TYPING_SPEED, child, setFeature, setSite } from "./schema.ts";
import type { Feature } from "./schema.ts";
import { spoofClients } from "./spoof.ts";
import { useSettings } from "./use-settings.ts";

type Line = { name: Feature; title: string; detail: string; needs?: Feature };

const FEATURES: Line[] = [
  { name: "focusVisibility", title: "Hide tab switches", detail: "Keep the page marked as visible when you leave." },
  { name: "fullscreen", title: "Always full screen", detail: "The page thinks it fills your screen." },
  { name: "resolutionLock", title: "Keep the full-screen size", detail: "Use the screen size even in a smaller window. Requires Always full screen.", needs: "fullscreen" },
  { name: "stayActive", title: "Stay active", detail: "Show yourself as available in Teams." },
  { name: "keyboard", title: "Hide keyboard shortcuts", detail: `The page gets what you type, but not shortcuts with ${onMac ? "⌘, ⌃ or ⌥" : `Ctrl, Alt or ${onWindows ? "the Windows key" : "Super"}`}.` },
  { name: "clipboardEvents", title: "Hide copy and paste", detail: "Copying and pasting work, and the page can't tell." },
  { name: "rightClick", title: "Always allow right-click", detail: "The page can't block the right-click menu." },
  { name: "selection", title: "Always allow selecting text", detail: "Text can be selected anywhere, and the page can't tell what you selected." },
  { name: "screenshare", title: "Disguise what you share", detail: `${onMac ? "The share window lets you" : "Below you can"} report it to the website as a full screen or a tab. Viewers still see only what you picked.` },
  { name: "screenshareCursor", title: "Keep the pointer in the share", detail: "When your pointer leaves the shared tab, viewers see it wait at the edge.", needs: "screenshare" },
  { name: "drm", title: "Match protected video support", detail: "Report the video formats supported by the selected browser." },
];

const PLATFORMS = [["win64", "Windows"], ["linux64", "Linux"], ["macos64", "macOS"]] as const;
const SHARES = [["screen", "Full screen"], ["tab", "Tab"]] as const;
const BROWSERS = [["chrome", "Chrome"], ["edge", "Edge"], ["firefox", "Firefox"], ["safari", "Safari"]] as const;

// Each half of the slider is ten times: slower to the left of the middle, faster to the right.
const position = (speed: number) => (Math.log10(speed) + 1) / 2;
const speedAt = (at: number) => {
  const speed = Number((10 ** (at * 2 - 1)).toPrecision(2));
  return Math.abs(at - 0.5) < 0.03 ? TYPING_SPEED.standard : Math.min(TYPING_SPEED.max, Math.max(TYPING_SPEED.min, speed));
};

export default function SpoofMode(_props: {}, cx: ViewContext<{}>) {
  const { Switch, Slider, Button, Choice, clear, onKeyDown } = useControls(cx);
  const settings = useSettings(cx);
  const [typed, setTyped] = cx.useState("");
  const { spoof, typing } = settings.get();
  const { features } = spoof;
  const toggle = (name: Feature, off = false) => (
    <Switch on={features[name]} off={off} onChange={(on) => void settings.update(setFeature(name, on))} />
  );
  const choose = (key: "platform" | "browser" | "shareAs") => (value: string) =>
    void settings.update((doc) => (child(doc, "spoof")[key] = value));
  const [error, setError] = cx.useState("");
  const request = cx.useRef(0);
  const add = (text: string) => {
    const worker = spoofClients()[0];
    if (!worker) return setError("Spoof Mode isn’t ready. Try again.");
    const id = ++request.current;
    const reply = `parsed-site-${cx.viewId}-${id}`;
    const off = message.on(({ client, source, topic, payload }) => {
      if (client !== worker.client || source !== "background" || topic !== reply) return;
      off();
      clearTimeout(timeout);
      if (id !== request.current) return;
      const host = typeof payload === "string" && payload;
      if (!host) return setError("Enter a website name or an http or https address.");
      setTyped("");
      setError("");
      if (!settings.get().spoof.sites.some((site) => site.host === host)) void settings.update(setSite(host, false));
    });
    const timeout = setTimeout(() => {
      off();
      if (id === request.current) setError("Couldn’t check the address. Try again.");
    }, 5000);
    send(worker.client, "parse-site", { reply, text });
  };
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col">
      <Group title="Spoof Mode" detail="Only listed sites use these settings. Affected tabs reload when you make changes.">
        <div onMouseDown={clear} class="flex flex-row items-center gap-2 px-3 py-2">
          <TextInput
            class="flex-1 min-w-0"
            placeholder="Add a site, like example.com"
            value={typed}
            onChange={(value) => {
              request.current++;
              setTyped(value);
              setError("");
            }}
            onSubmit={add}
          />
          <Button name="Add" off={!typed.trim()} onClick={() => add(typed)} />
        </div>
        {error ? <div class="px-3 py-2 text-foreground">{error}</div> : null}
        {spoof.sites.map(({ host, subdomains }) => (
          <Row title={host}>
            <div class="text-[12px] leading-[15px] text-muted">Include subdomains</div>
            <Switch on={subdomains} onChange={(on) => void settings.update(setSite(host, on))} />
            <Button name="Remove" onClick={() => void settings.update(setSite(host, null))} />
          </Row>
        ))}
      </Group>
      <Group title="On these websites">
        {FEATURES.map(({ name, title, detail, needs }) => {
          const off = !!needs && !features[needs];
          return <Row title={title} detail={detail} off={off}>{toggle(name, off)}</Row>;
        })}
      </Group>
      <Group title="What they see">
        <Row title="Change operating system" detail="Show sites the system you choose below.">{toggle("osPlatform")}</Row>
        <Row title="System" off={!features.osPlatform}>
          <Choice options={PLATFORMS} value={spoof.platform} off={!features.osPlatform} onChange={choose("platform")} />
        </Row>
        <Row title="Change browser" detail="Show sites the browser you choose below.">{toggle("browserIdentity")}</Row>
        <Row title="Browser" off={!features.browserIdentity}>
          <Choice options={BROWSERS} value={spoof.browser} off={!features.browserIdentity} onChange={choose("browser")} />
        </Row>
        {onMac ? null : (
          <Row title="Report what you share as" off={!features.screenshare}>
            <Choice options={SHARES} value={spoof.shareAs} off={!features.screenshare} onChange={choose("shareAs")} />
          </Row>
        )}
      </Group>
      <Group title="Type Clipboard" detail={`Press ${TYPE_KEYS_SHOWN} in a text field on one of these websites to type what you copied. Any key or click stops it.`}>
        <Row title="Typing speed">
          <Slider
            value={position(typing.speed)}
            label={`${typing.speed}×`}
            onChange={(at) => {
              const speed = speedAt(at);
              if (speed !== settings.get().typing.speed) void settings.update((doc) => (child(doc, "typing").speed = speed));
            }}
          />
        </Row>
      </Group>
    </div>
  );
}
