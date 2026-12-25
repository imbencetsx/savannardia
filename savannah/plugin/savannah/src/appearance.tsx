import type { ViewContext } from "ardia/ui";
import { Group, Row, useControls } from "./controls.tsx";
import { useFeatures, type Feature } from "./features.tsx";
import { sidebarButtons } from "./pictures.ts";
import { onMac } from "./platform.ts";
import { NAV_ICON } from "./schema.ts";
import { useSettings } from "./use-settings.ts";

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
  ["tintedGlass", onMac ? "Tinted glass" : "Tinted pop-ups", "The sidebar's color in pop-ups, search bars and dialogs."],
  ["popIn", "Pop-in animations", `For the new tab bar${onMac ? ", the site panel and downloads" : ""}.`],
  ["accentColors", "Savannah's accent colors", "As strong as the sidebar shows them. Only the glow is vivid."],
];

export default function Appearance(_props: {}, cx: ViewContext<{}>) {
  const controls = useControls(cx);
  const { Slider, Choice, Pictures, onKeyDown } = controls;
  const settings = useSettings(cx);
  const { rows, slider } = useFeatures(controls, settings);
  const { navIconSize } = settings.get();
  const setSize = (next: number | null) => {
    if (next !== settings.get().navIconSize) void settings.update((doc) => (doc.navIconSize = next));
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
        {slider("glassColor", "Color strength", `At 100% ${onMac ? "the glass is" : "pop-ups are"} as colorful as the sidebar.`, "%")}
        {onMac ? slider("glassSolid", "Glass solidness", "Lower lets more of the page through.", "%") : null}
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
