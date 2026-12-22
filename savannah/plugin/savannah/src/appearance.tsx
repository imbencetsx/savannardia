import type { ViewContext } from "ardia/ui";
import { Group, Row, useControls } from "./controls.tsx";
import { NAV_ICON, type Switchable } from "./schema.ts";
import { useSettings } from "./use-settings.ts";

type Feature = [name: Switchable, title: string, detail: string];

const BARS: Feature[] = [
  ["newTabBar", "Savannah's new tab bar", "⌘T opens an empty bar in the middle of the page."],
  ["recentPages", "Recent pages in the new tab bar", "Your last three, before you type anything."],
  ["longAddress", "Longer address bar", "Opens wide enough for a whole URL, without the info button."],
  ["compactSitePanel", "Compact site panel", "Savannah's small panel in place of Ardia's Site Controls."],
  ["loadingGlow", "Glow while loading", "Show your profile colors under the address bar."],
];

const POP_UPS: Feature[] = [
  ["popUps", "Savannah's pop-ups", "One clean style, with messages at the page's corner."],
  ["tintedGlass", "Tinted glass", "Your accent color in pop-ups, search bars and dialogs."],
  ["popIn", "Pop-in animations", "For the new tab bar, the site panel and downloads."],
  ["accentColors", "Savannah's accent colors", "A vivid color from the middle of your profile's."],
];

export default function Appearance(_props: {}, cx: ViewContext<{}>) {
  const { Switch, Slider, onKeyDown } = useControls(cx);
  const settings = useSettings(cx);
  const { navIconSize } = settings.get();
  const size = navIconSize ?? NAV_ICON.ardia;
  const setSize = (next: number | null) => {
    if (next !== settings.get().navIconSize) void settings.update((doc) => (doc.navIconSize = next));
  };
  const rows = (features: Feature[]) =>
    features.map(([name, title, detail]) => (
      <Row title={title} detail={detail}>
        <Switch on={settings.get()[name]} onChange={(on) => void settings.update((doc) => (doc[name] = on))} />
      </Row>
    ));
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col">
      <Group title="Savannah">{rows(BARS)}</Group>
      <Group title="Savannah pop-ups and color">{rows(POP_UPS)}</Group>
      <Group title="Savannah navigation icons">
        <Row title="Navigation icon size" detail="Sidebar, back, forward and reload.">
          <Slider
            value={(size - NAV_ICON.min) / (NAV_ICON.max - NAV_ICON.min)}
            label={`${size}`}
            onChange={(at) => setSize(Math.round((NAV_ICON.min + at * (NAV_ICON.max - NAV_ICON.min)) * 2) / 2)}
          />
        </Row>
        <Row title="Ardia's navigation icons" detail="Larger and bolder, closer together.">
          <Switch on={navIconSize === null} onChange={(on) => setSize(on ? null : NAV_ICON.standard)} />
        </Row>
      </Group>
    </div>
  );
}
