import type { ViewContext } from "ardia/ui";
import { call } from "ardia/browser";
import { changed as stateChanged } from "ardia/state";
import { Group, Row, Slider, Switch } from "./controls.tsx";
import { NAV_ICON, setLiquidSidebar } from "./schema.ts";
import { useSettings } from "./use-settings.ts";

type Profile = { id: string; name: string };

export default function Appearance(_props: {}, cx: ViewContext<{}>) {
  const settings = useSettings(cx);
  const [profiles, setProfiles] = cx.useState<Profile[]>([]);
  const wired = cx.useRef(false);
  if (!wired.current) {
    wired.current = true;
    const load = () => void call("profiles.list").then((all: Profile[]) => setProfiles(all)).catch(() => {});
    stateChanged.on((change: { profilesChanged: boolean }) => change.profilesChanged && load());
    load();
  }
  const { navIconSize, loadingGlow, compactSitePanel, liquidSidebar } = settings.get();
  const size = navIconSize ?? NAV_ICON.ardia;
  const setSize = (next: number | null) => {
    if (next !== settings.get().navIconSize) void settings.update((doc) => (doc.navIconSize = next));
  };
  return (
    <div class="flex flex-col">
      <Group title="Savannah">
        <Row title="Navigation icon size" detail="Back, forward and reload." off={navIconSize === null}>
          <Slider
            value={(size - NAV_ICON.min) / (NAV_ICON.max - NAV_ICON.min)}
            label={`${Math.round(size * 10) / 10} pt`}
            off={navIconSize === null}
            onChange={(at) => setSize(Math.round(NAV_ICON.min + at * (NAV_ICON.max - NAV_ICON.min)))}
          />
        </Row>
        <Row title="Use Ardia's own icon size">
          <Switch on={navIconSize === null} onChange={(on) => setSize(on ? null : NAV_ICON.standard)} />
        </Row>
        <Row title="Glow while loading" detail="Your profile's colors along the bottom of the address bar while a page loads.">
          <Switch on={loadingGlow} onChange={(on) => void settings.update((doc) => (doc.loadingGlow = on))} />
        </Row>
        <Row title="Compact site panel" detail="Savannah's small panel instead of Ardia's Site Controls.">
          <Switch on={compactSitePanel} onChange={(on) => void settings.update((doc) => (doc.compactSitePanel = on))} />
        </Row>
      </Group>
      {profiles.length ? (
        <Group title="Liquid Glass sidebar" detail="Choose the profiles whose sidebar is made of Liquid Glass.">
          {profiles.map(({ id, name }) => (
            <Row title={name}>
              <Switch
                on={liquidSidebar.includes(id)}
                onChange={(on) => void settings.update(setLiquidSidebar(id, on))}
              />
            </Row>
          ))}
        </Group>
      ) : null}
    </div>
  );
}
