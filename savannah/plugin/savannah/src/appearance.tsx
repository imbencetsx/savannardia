import type { ViewContext } from "ardia/ui";
import { Group, Row, useControls } from "./controls.tsx";
import { sidebarButtons } from "./pictures.ts";
import { NAV_ICON, NUMBERS, setAgent, type Adjustable, type Switchable } from "./schema.ts";
import { useAgents } from "./use-agents.ts";
import { useSettings } from "./use-settings.ts";

type Feature = [name: Switchable, title: string, detail: string];

const BARS: Feature[] = [
  ["longAddress", "Longer address bar", "Opens wide enough for a whole URL, without the info button."],
  ["compactSitePanel", "Compact site panel", "Savannah's small panel in place of Ardia's Site Controls."],
  ["loadingGlow", "Glow while loading", "Show your profile colors under the address bar."],
];

const START = [
  ["pinned", "Pinned"],
  ["recent", "Recent"],
  ["both", "Both"],
  ["none", "Nothing"],
] as const;

const POP_UPS: Feature[] = [
  ["popUps", "Savannah's pop-ups", "One clean style, with messages at the page's corner."],
  ["tintedGlass", "Tinted glass", "The sidebar's color in pop-ups, search bars and dialogs."],
  ["popIn", "Pop-in animations", "For the new tab bar, the site panel and downloads."],
  ["accentColors", "Savannah's accent colors", "As strong as the sidebar shows them. Only the glow is vivid."],
];

const TERMINAL: Feature[] = [
  ["terminal", "Terminal", "⌃⌘T opens your AI agents beside the page. They see which page you’re on."],
];

export default function Appearance(_props: {}, cx: ViewContext<{}>) {
  const { Switch, Slider, Choice, Several, Pictures, onKeyDown } = useControls(cx);
  const settings = useSettings(cx);
  const { profiles, agents } = useAgents(cx);
  const { navIconSize, terminal, terminalAgents } = settings.get();
  const setSize = (next: number | null) => {
    if (next !== settings.get().navIconSize) void settings.update((doc) => (doc.navIconSize = next));
  };
  const rows = (features: Feature[]) =>
    features.map(([name, title, detail]) => (
      <Row title={title} detail={detail}>
        <Switch on={settings.get()[name]} onChange={(on) => void settings.update((doc) => (doc[name] = on))} />
      </Row>
    ));
  const slider = (name: Adjustable, title: string, detail: string, unit = "") => {
    const { min, max, step } = NUMBERS[name];
    const value = settings.get()[name];
    return (
      <Row title={title} detail={detail}>
        <Slider
          value={(value - min) / (max - min)}
          label={`${value}${unit}`}
          onChange={(at) => {
            const next = Math.round((min + at * (max - min)) / step) * step;
            if (next !== settings.get()[name]) void settings.update((doc) => (doc[name] = next));
          }}
        />
      </Row>
    );
  };
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col">
      <Group title="Command bar" detail="The height and width go for every Command bar style.">
        <Row title="Before you type" detail="Savannah's bar opens with these.">
          <Choice
            options={START}
            value={settings.get().startPages}
            onChange={(pages) => void settings.update((doc) => (doc.startPages = pages))}
          />
        </Row>
        {slider("barLift", "Height above the center", "At 0 it opens in the exact middle of the window.", "%")}
        {slider("barWidth", "Bar width", "It never gets wider than the window.")}
      </Group>
      <Group title="Savannah address bar and site panel">
        {rows(BARS)}
        {slider("addressWidth", "Address bar width", "How far the longer address bar opens.")}
      </Group>
      <Group title="Savannah pop-ups and color">
        {rows(POP_UPS)}
        {slider("glassColor", "Color strength", "At 100% the glass is as colorful as the sidebar.", "%")}
        {slider("glassSolid", "Glass solidness", "Lower lets more of the page through.", "%")}
      </Group>
      <Group title="Savannah terminal" detail="It runs apart from the browser and starts when you first open it.">
        {rows(TERMINAL)}
        {profiles.map(({ id, name }) => (
          <Row title={profiles.length > 1 ? `Agents in ${name}` : "Agents"} detail="Only these show in it." off={!terminal}>
            <Several
              options={agents}
              values={terminalAgents[id] ?? []}
              off={!terminal}
              onChange={(agent, on) => void settings.update(setAgent(id, agent, on))}
            />
          </Row>
        ))}
        {slider("terminalWidth", "Terminal width", "You can also drag its edge.")}
      </Group>
      <Group title="Savannah sidebar buttons">
        <Pictures
          options={[
            ["ardia", "Ardia", sidebarButtons(NAV_ICON.ardia, true)],
            ["savannah", "Savannah", sidebarButtons(navIconSize ?? NAV_ICON.standard, false)],
          ]}
          value={navIconSize === null ? "ardia" : "savannah"}
          onChange={(style) => setSize(style === "ardia" ? null : (navIconSize ?? NAV_ICON.standard))}
        />
        {navIconSize === null ? null : (
          <Row title="Button size" detail="Sidebar, back, forward and reload.">
            <Slider
              value={(navIconSize - NAV_ICON.min) / (NAV_ICON.max - NAV_ICON.min)}
              label={`${navIconSize}`}
              onChange={(at) => setSize(Math.round((NAV_ICON.min + at * (NAV_ICON.max - NAV_ICON.min)) * 2) / 2)}
            />
          </Row>
        )}
      </Group>
    </div>
  );
}
