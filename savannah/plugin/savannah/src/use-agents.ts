import type { ViewContext } from "ardia/ui";
import { call } from "ardia/browser";
import { exists, paths, readText } from "ardia/fs";
import { AGENTS } from "./schema.ts";

type Profile = { id: string; name: string };

/** The profiles, and the agents the terminal found when it last started: all of them before it ever has. */
export function useAgents(cx: ViewContext<{}>) {
  const [profiles, setProfiles] = cx.useState<Profile[]>([]);
  const [installed, setInstalled] = cx.useState<string[]>(AGENTS.map(([agent]) => agent));
  const asked = cx.useRef(false);
  if (!asked.current) {
    asked.current = true;
    const failed = (error: unknown) => console.error("couldn't list the terminal's agents", String(error));
    call("profiles.list", {}).then((list) => setProfiles(list as Profile[])).catch(failed);
    const file = `${paths().dataDir}/terminal/installed`;
    exists(file)
      .then(async (there) => there && setInstalled((await readText(file)).split(" ")))
      .catch(failed);
  }
  return { profiles, agents: AGENTS.filter(([agent]) => installed.includes(agent)) };
}
