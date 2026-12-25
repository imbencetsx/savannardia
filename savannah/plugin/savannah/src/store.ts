import { parseDocument, readSettings } from "./schema.ts";
import type { Document, SavannahSettings } from "./schema.ts";

export type Settings = {
  /** Resolves once the file has been read for the first time. */
  ready: Promise<void>;
  get(): SavannahSettings;
  onChange(listener: (settings: SavannahSettings) => void): () => void;
  /** Changes the file through `edit`. False if it is broken or can't be written, and then it is left alone. */
  update(edit: (doc: Document) => void): Promise<boolean>;
};

export type SettingsFile = {
  /** The text, or null when there is no file. */
  read(): Promise<string | null>;
  write(text: string): Promise<void>;
};

export function createStore(file: SettingsFile, onWindows = false): Settings & { reload(): Promise<void> } {
  let current = readSettings({}, onWindows);
  let turn: Promise<unknown> = Promise.resolve();
  const listeners = new Set<(settings: SavannahSettings) => void>();

  const inTurn = <T>(task: () => Promise<T>): Promise<T> => {
    const next = turn.then(task);
    turn = next.catch(() => {});
    return next;
  };
  const show = (doc: Document) => {
    const next = readSettings(doc, onWindows);
    if (JSON.stringify(next) === JSON.stringify(current)) return;
    current = next;
    for (const listener of [...listeners]) {
      try {
        listener(current);
      } catch (error) {
        console.error("a settings listener failed", String(error));
      }
    }
  };
  const load = async () => {
    try {
      return parseDocument(await file.read());
    } catch {
      return null;
    }
  };
  const reload = () =>
    inTurn(async () => {
      const doc = await load();
      if (doc) show(doc);
    });

  return {
    ready: reload(),
    reload,
    get: () => current,
    onChange(listener) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    update: (edit) =>
      inTurn(async () => {
        const doc = await load();
        if (!doc) return false;
        edit(doc);
        try {
          await file.write(`${JSON.stringify(doc, null, 2)}\n`);
        } catch (error) {
          console.error("couldn't save savannah.json", String(error));
          return false;
        }
        show(doc);
        return true;
      }),
  };
}
