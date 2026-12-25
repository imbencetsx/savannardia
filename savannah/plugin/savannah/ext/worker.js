importScripts("model.js", "rules.js", "menu.js");

const { normalize, options, matches } = savannahModel;
const major =
  navigator.userAgentData?.brands.find((b) => b.brand === "Chromium")?.version ??
  /Chrome\/(\d+)/.exec(navigator.userAgent)?.[1];
const dnr = chrome.declarativeNetRequest;
const scripting = chrome.scripting;
let current = normalize(),
  identity;
let pending = chrome.storage.local.get("spoof").then(({ spoof }) => {
  current = normalize(spoof);
  identity = options(current, major).identity;
});

function enqueue(task) {
  pending = pending.then(task).catch((error) => console.warn("Spoof update failed", error.name));
}

// Unlike navigation rules, subresource rules belong to a tab. An unlisted
// page requesting a listed resource must not acquire its identity.
async function scope(tabId, url) {
  if (tabId < 0) return;
  const id = tabId + 1;
  const addRules =
    identity && matches(current.sites, url)
      ? [
          {
            id,
            action: { type: "modifyHeaders", requestHeaders: headers(identity) },
            condition: { tabIds: [tabId], excludedResourceTypes: ["main_frame"], urlFilter: "|http" },
          },
        ]
      : [];
  await dnr.updateSessionRules({ removeRuleIds: [id], addRules });
}

async function inject(tabId, documentIds) {
  if (!documentIds.length) return;
  const js = files(current);
  js.splice(1, 0, "page/embedded.js");
  await scripting.executeScript({ target: { tabId, documentIds }, files: js, world: "MAIN", injectImmediately: true });
}

async function sync(input) {
  const next = normalize(input);
  const old = current;
  const js = files(next);
  const matchesList = next.sites.map((s) => "*://" + (s.subdomains ? "*." : "") + s.host + "/*");
  const spec = {
    id: "spoof",
    js,
    matches: matchesList,
    world: "MAIN",
    runAt: "document_start",
    allFrames: true,
    matchOriginAsFallback: true,
    persistAcrossSessions: true,
  };
  const [registered] = await scripting.getRegisteredContentScripts({ ids: ["spoof"] });
  if (registered && !matchesList.length) await scripting.unregisterContentScripts({ ids: ["spoof"] });
  else if (registered) await scripting.updateContentScripts([spec]);
  else if (matchesList.length) await scripting.registerContentScripts([spec]);

  const shown = options(next, major).identity;
  await dnr.updateDynamicRules({
    removeRuleIds: (await dnr.getDynamicRules()).map((r) => r.id),
    addRules: navigationRules(next.sites, shown),
  });
  // Together, and only once the rules are in: a tab never gets one's sites with the other's identity.
  [current, identity] = [next, shown];
  await chrome.storage.local.set({ spoof: next });
  const tabs = await chrome.tabs.query({});
  await Promise.allSettled(
    tabs.map(async (tab) => {
      const before = matches(old.sites, tab.url),
        after = matches(next.sites, tab.url);
      if (!before && !after) return;
      await scope(tab.id, tab.url);
      if (before !== after) return;
      const frames = await chrome.webNavigation.getAllFrames({ tabId: tab.id });
      const root = frames?.find((f) => !f.frameId);
      if (matches(next.sites, root?.url)) {
        await observe(tab.id, root.documentId);
        await Promise.allSettled(frames.map((f) => inject(tab.id, [f.documentId])));
        if (next.features.resolutionLock || old.features.resolutionLock)
          ardiaPluginBridge.send("spoof-layout", new URL(root.url).hostname);
      }
    }),
  );
}

ardiaPluginBridge.on("spoof", ({ spoof, revision }) => enqueue(async () => {
  await sync(spoof);
  ardiaPluginBridge.send("spoof-ready", revision);
}));
ardiaPluginBridge.on("parse-site", ({ reply, text }) => {
  ardiaPluginBridge.send(reply, savannahModel.siteTyped(text));
});
chrome.tabs.onRemoved.addListener((id) => enqueue(() => scope(id, "")));
chrome.webNavigation.onCommitted.addListener(({ tabId, frameId, documentId, url }) =>
  enqueue(async () => {
    if (!frameId) {
      await scope(tabId, url);
      if (matches(current.sites, url)) {
        await observe(tabId, documentId);
        if (current.features.fullscreen && current.features.resolutionLock)
          ardiaPluginBridge.send("spoof-layout", new URL(url).hostname);
      }
      return;
    }
    if (!current.sites.length) return;
    const root = await chrome.webNavigation.getFrame({ tabId, frameId: 0 });
    if (matches(current.sites, root?.url)) await inject(tabId, [documentId]);
  }),
);

// Listen in the extension's isolated world. No page data crosses the
// bridge. Only the worker derives the sender's hostname.
function observe(tabId, documentId) {
  return scripting.executeScript({
    target: { tabId, documentIds: [documentId] },
    func: () => {
      if (globalThis.observingSpoof) return;
      globalThis.observingSpoof = true;
      window.addEventListener("savannah-layout", () => chrome.runtime.sendMessage("layout"));
    },
  });
}
chrome.runtime.onMessage.addListener((message, sender) => {
  if (message === "layout" && sender.frameId === 0 && matches(current.sites, sender.url))
    ardiaPluginBridge.send("spoof-layout", new URL(sender.url).hostname);
});
