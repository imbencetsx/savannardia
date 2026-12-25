import { changed, exists, paths, readText, rename, watch, writeText } from "ardia/fs";
import { onWindows } from "./platform.ts";
import { createStore } from "./store.ts";
import type { Settings } from "./store.ts";

export type { SavannahSettings } from "./schema.ts";
export type { Settings } from "./store.ts";

let opened: Settings | null = null;

/** The one owner of `savannah.json` on the plugin's side. */
export function openSettings(): Settings {
  if (opened) return opened;
  const path = `${paths().dataDir}/savannah.json`;
  const store = createStore({
    read: async () => ((await exists(path)) ? await readText(path) : null),
    async write(text) {
      await writeText(`${path}.plugin`, text);
      await rename(`${path}.plugin`, path);
    },
  }, onWindows);
  const plain = (name: string) => name.replaceAll("\\", "/");
  changed.on((event: { path: string }) => {
    if (plain(event.path) === plain(path)) void store.reload();
  });
  watch(path).catch((error: unknown) => console.error("couldn't watch savannah.json", String(error)));
  opened = store;
  return store;
}
