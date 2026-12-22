import type { ViewContext } from "ardia/ui";
import { Group, Row, useControls } from "./controls.tsx";
import { NAV_ICON } from "./schema.ts";
import { useSettings } from "./use-settings.ts";

export default function Appearance(_props: {}, cx: ViewContext<{}>) {
  const { Switch, Slider, onKeyDown } = useControls(cx);
  const settings = useSettings(cx);
  const { navIconSize, loadingGlow, compactSitePanel, colorWheel } = settings.get();
  const size = navIconSize ?? NAV_ICON.ardia;
  const setSize = (next: number | null) => {
    if (next !== settings.get().navIconSize) void settings.update((doc) => (doc.navIconSize = next));
  };
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col">
      <Group title="Savannah">
        <Row title="Navigation icon size" detail="Back, forward and reload." off={navIconSize === null}>
          <Slider
            value={(size - NAV_ICON.min) / (NAV_ICON.max - NAV_ICON.min)}
            label={`${Math.round(size * 10) / 10} pt`}
            off={navIconSize === null}
            onChange={(at) => setSize(Math.round(NAV_ICON.min + at * (NAV_ICON.max - NAV_ICON.min)))}
          />
        </Row>
        <Row title="Use the default icon size">
          <Switch on={navIconSize === null} onChange={(on) => setSize(on ? null : NAV_ICON.ardia)} />
        </Row>
        <Row title="Glow while loading" detail="Show your profile colors under the address bar.">
          <Switch on={loadingGlow} onChange={(on) => void settings.update((doc) => (doc.loadingGlow = on))} />
        </Row>
        <Row title="Compact site panel" detail="Savannah's small panel in place of Ardia's Site Controls.">
          <Switch on={compactSitePanel} onChange={(on) => void settings.update((doc) => (doc.compactSitePanel = on))} />
        </Row>
        <Row title="Color wheel" detail="Edit profile themes with the full color wheel instead of Ardia's color pad.">
          <Switch on={colorWheel} onChange={(on) => void settings.update((doc) => (doc.colorWheel = on))} />
        </Row>
      </Group>
    </div>
  );
}
