import type { ViewContext } from "ardia/ui";
import { Group, Row, useControls } from "./controls.tsx";
import { useFeatures, type Feature } from "./features.tsx";
import { onMac, onWindows } from "./platform.ts";
import { setAgent } from "./schema.ts";
import { useAgents } from "./use-agents.ts";
import { useSettings } from "./use-settings.ts";

const KEY = onMac ? "⌃⌘T" : onWindows ? "Ctrl+Win+A" : "Ctrl+Super+T";
const terminal = (blind: boolean): Feature[] => [
  ["terminal", onWindows ? "AI terminal" : "Terminal", `${KEY} opens your AI agents beside the page. ${blind ? "On Windows they can’t see or use the browser yet." : "They see which page you’re on."}`],
];
const ASKING: Feature[] = [
  ["terminalNeverAsks", "Never ask", "Agents use this browser, with your logins, and files in their own folder without asking you. A page could trick one, so turn it off before you use them on sites you don’t trust. Counts from an agent’s next start."],
];

/** In Settings → Automations, where it is a feature like the others. */
export default function Terminal(_props: {}, cx: ViewContext<{}>) {
  return onWindows ? <div /> : section(cx, "Terminal and AI agents");
}

/** In Settings → Advanced on Windows, where it is off until someone turns it on here. */
export function Experimental(_props: {}, cx: ViewContext<{}>) {
  return onWindows ? section(cx, "Experimental") : <div />;
}

function section(cx: ViewContext<{}>, title: string) {
  const controls = useControls(cx);
  const { Several, onKeyDown } = controls;
  const settings = useSettings(cx);
  const { rows, slider } = useFeatures(controls, settings);
  const { profiles, agents, blind } = useAgents(cx);
  const { terminal: on, terminalAgents } = settings.get();
  const all = on || !onWindows;
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col">
      <Group title={title} detail={all ? "Right-click an agent to unload it and go on later, or to quit its session." : "Not finished, and off until you turn it on."}>
        {rows(terminal(blind))}
        {all && profiles.map(({ id, name }) => (
          <Row title={profiles.length > 1 ? `Agents in ${name}` : "Agents"} detail="Only these show in it." off={!on}>
            <Several
              options={agents}
              values={terminalAgents[id] ?? []}
              off={!on}
              onChange={(agent, has) => void settings.update(setAgent(id, agent, has))}
            />
          </Row>
        ))}
        {all && rows(ASKING)}
        {all && slider("terminalWidth", "Terminal width", "You can also drag its edge.")}
      </Group>
    </div>
  );
}
