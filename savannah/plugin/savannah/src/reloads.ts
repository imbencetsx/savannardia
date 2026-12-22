/** Which tabs reload by themselves, and when one may. For as long as the tab is open, this launch. */

export const intervals = [["off", "Off"], ["1", "1m"], ["5", "5m"], ["15", "15m"], ["30", "30m"], ["60", "1h"]] as const;

export type TabState = { url: string; loading: boolean; asleep: boolean; discarded: boolean; unloaded: boolean };

export type Reloads = {
  set(tab: string, minutes: number | null): void;
  minutes(tab: string): number | null;
};

export const mayReload = (tab: TabState | null): tab is TabState =>
  !!tab && !tab.asleep && !tab.discarded && !tab.unloaded && !tab.loading;

export function createReloads(host: {
  every(milliseconds: number, run: () => void): () => void;
  tab(id: string): TabState | null;
  /** Whether the page holds something typed that a reload would lose. */
  typed(id: string): Promise<boolean>;
  reload(id: string): void;
}): Reloads {
  const running = new Map<string, { minutes: number; stop: () => void }>();

  const tick = async (id: string, entry: object) => {
    const before = host.tab(id);
    if (!mayReload(before) || (await host.typed(id))) return;
    const after = host.tab(id);
    if (running.get(id) === entry && mayReload(after) && after.url === before.url) host.reload(id);
  };

  return {
    minutes: (id) => running.get(id)?.minutes ?? null,
    set(id, minutes) {
      running.get(id)?.stop();
      running.delete(id);
      if (minutes === null) return;
      const entry = { minutes, stop: () => {} };
      entry.stop = host.every(minutes * 60_000, () => {
        tick(id, entry).catch((error) => console.error("couldn't reload a tab", String(error)));
      });
      running.set(id, entry);
    },
  };
}
