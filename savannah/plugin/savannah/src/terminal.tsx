import type { ViewContext } from "ardia/ui";
import { Group, Row, useControls } from "./controls.tsx";
import { useFeatures, type Feature } from "./features.tsx";
import { onMac, onWindows } from "./platform.ts";
import { setAgent } from "./schema.ts";
import { useAgents } from "./use-agents.ts";
import { useSettings } from "./use-settings.ts";

const KEY = onMac ? "⌃⌘T" : onWindows ? "Ctrl+Win+T" : "Ctrl+Super+T";
const terminal = (blind: boolean): Feature[] => [
  ["terminal", "Terminal", `${KEY} opens your AI agents beside the page. ${blind ? "On Windows they can’t see or use the browser yet." : "They see which page you’re on."}`],
];
const ASKING: Feature[] = [
  ["terminalNeverAsks", "Never ask", "Agents use this browser, with your logins, and files in their own folder without asking you. A page could trick one, so turn it off before you use them on sites you don’t trust. Counts from an agent’s next start."],
];

export default function Terminal(_props: {}, cx: ViewContext<{}>) {
  const controls = useControls(cx);
  const { Several, onKeyDown } = controls;
  const settings = useSettings(cx);
  const { rows, slider } = useFeatures(controls, settings);
  const { profiles, agents, blind } = useAgents(cx);
  const { terminal: on, terminalAgents } = settings.get();
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col">
      <Group title="Terminal and AI agents" detail="Right-click an agent to unload it and go on later, or to quit its session.">
        {rows(terminal(blind))}
        {profiles.map(({ id, name }) => (
          <Row title={profiles.length > 1 ? `Agents in ${name}` : "Agents"} detail="Only these show in it." off={!on}>
            <Several
              options={agents}
              values={terminalAgents[id] ?? []}
              off={!on}
              onChange={(agent, has) => void settings.update(setAgent(id, agent, has))}
            />
          </Row>
        ))}
        {rows(ASKING)}
        {slider("terminalWidth", "Terminal width", "You can also drag its edge.")}
      </Group>
    </div>
  );
}
