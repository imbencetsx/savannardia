import { broadcast, connected, disconnected, list as extensions, message } from "ardia/extensions";
import { attach, detach, send } from "ardia/cdp";
import { call } from "ardia/browser";
import { command, notify } from "ardia/chrome";
import { active, open, list, updated, closed } from "ardia/tabs";
import { hostOf, inheritedSite, setSite, spoofChanged, spoofs } from "./schema.ts";
import { onMac } from "./platform.ts";
import type { SavannahSettings } from "./schema.ts";
import type { Settings } from "./settings.ts";

type Tab = { id: string; url?: string | null };
type Metrics = { width: number; height: number; viewportWidth: number; viewportHeight: number };
type Lock = { session: number; url: string };

// The Mac's share window tells the page itself, in the middle of a share, so it's no news there.
const told = ({ spoof }: SavannahSettings) => (onMac ? { ...spoof, shareAs: undefined } : spoof);

// The WebKit bridge also connects, but only the bundled worker applies rules.
export function spoofClients() {
  const { extensions: installed, clients } = extensions();
  return clients.filter(({ extension }) => installed.some((item) => item.name === "spoof" && item.id === extension));
}

export async function startSpoof(settings: Settings): Promise<() => void> {
  const offCommand = command.on(({ command }) => {
    if (command !== "savannah.toggleSpoof") return;
    const url = active()?.url ?? "";
    const host = hostOf(url);
    if (!host) return void notify("Spoof Mode", "Open a website first.");
    const current = settings.get();
    if (inheritedSite(current, host)) {
      return void open("ardia://settings/advanced");
    }
    void settings.update(setSite(host, spoofs(current, url) ? null : false));
  });
  let applied = settings.get();
  let revision = 0;
  const waiting = new Set<number>();
  const ready = (client: number) => {
    if (!waiting.delete(client) || waiting.size || stopped) return;
    reloadChanged();
    applied = settings.get();
  };
  const reloadChanged = () => {
    for (const tab of list()) {
      if (tab.url && spoofChanged(applied, settings.get(), tab.url))
        void call("tabs.reload", { tab: tab.id }).catch((error) => console.error("couldn't reload", String(error)));
    }
  };
  const locks = new Map<string, Lock>();
  let stopped = false;
  function listed(tab: Tab) {
    return !!tab.url && spoofs(settings.get(), tab.url);
  }
  async function release(id: string) {
    const lock = locks.get(id);
    if (!lock) return;
    locks.delete(id);
    try {
      await send(lock.session, "Emulation.clearDeviceMetricsOverride", {});
    } finally {
      await detach(lock.session);
    }
  }
  // An isolated script only signals that size may have changed. Read the
  // dimensions from the matching tab itself, including when URLs repeat.
  async function resize(tab: Tab) {
    if (stopped || !listed(tab) || !tab.url) return release(tab.id);

    const { session } = await attach(tab.id);
    try {
      const probe = (await send(session, "Runtime.evaluate", {
        expression: "window.__savannahSpoof?.metrics || null",
        returnByValue: true,
      })) as { result?: { result?: { value?: Metrics }; value?: Metrics } };
      const m = probe.result?.result?.value ?? probe.result?.value;
      if (!m || stopped) return;
      const { width, height, viewportWidth, viewportHeight } = m;
      if (![width, height, viewportWidth, viewportHeight].every((n) => Number.isInteger(n) && n > 0 && n <= 16384))
        return;
      await send(session, "Emulation.setDeviceMetricsOverride", {
        width,
        height,
        scale: Math.min(viewportWidth / width, viewportHeight / height),
        deviceScaleFactor: 0,
        mobile: false,
      });
      if (!stopped && list().some((t: Tab) => t.id === tab.id && tab.url === t.url && listed(t)))
        locks.set(tab.id, { session, url: tab.url });
    } finally {
      if (locks.get(tab.id)?.session !== session) await detach(session);
    }
  }
  let pending = Promise.resolve();
  function queue(task: () => Promise<void>) {
    pending = pending.then(task).catch(() => {}); // Navigation can dispose a target mid-request.
  }
  const offMessage = message.on(({ client, topic, payload, source }) => {
    if (source === "background" && topic === "spoof-ready" && payload === revision) return ready(client);
    if (source !== "background" || topic !== "spoof-layout" || typeof payload !== "string") return;
    for (const tab of list()) {
      if (!listed(tab) || !tab.url || hostOf(tab.url) !== hostOf(`http://${payload}/`)) continue;
      queue(async () => {
        await release(tab.id);
        await resize(tab);
      });
    }
  });
  const offUpdate = updated.on((tab: Tab | null) => {
    if (!tab) return;
    if (locks.has(tab.id) && locks.get(tab.id)?.url !== tab.url) queue(() => release(tab.id));
  });
  const offClose = closed.on((tab: Tab) => queue(() => release(tab.id)));
  const publish = () => {
    const tabs = list();
    for (const id of locks.keys()) {
      if (!tabs.some((tab: Tab) => tab.id === id && listed(tab))) queue(() => release(id));
    }
    waiting.clear();
    for (const { client } of spoofClients()) waiting.add(client);
    broadcast("spoof", { spoof: told(settings.get()), revision: ++revision });
  };
  const offConnect = connected.on(publish);
  const offDisconnect = disconnected.on(publish);
  let last = JSON.stringify(told(settings.get()));
  const unsubscribe = settings.onChange((s) => {
    const next = JSON.stringify(told(s));
    if (next === last) return;
    last = next;
    publish();
    // Chrome puts the idle worker to sleep, and only a page loading wakes it.
    // Awake, it connects, is told of the change, and `ready` loads the page again.
    if (!waiting.size) reloadChanged();
  });
  publish();
  return () => {
    stopped = true;
    unsubscribe();
    offConnect();
    offDisconnect();
    offCommand();
    offMessage();
    offClose();
    offUpdate();
    for (const id of locks.keys()) void release(id).catch(() => {});
  };
}
