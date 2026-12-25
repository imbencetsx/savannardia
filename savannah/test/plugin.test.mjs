import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { charactersOf, delayAfter, firstPress, keyFor } from "../plugin/savannah/src/keystrokes.ts";
import { createReloads, intervals, mayReload } from "../plugin/savannah/src/reloads.ts";
import { NUMBERS, SWITCHES, readSettings, setAgent, setFeature, inheritedSite, setSite, spoofChanged, spoofs } from "../plugin/savannah/src/schema.ts";
import { keyboard } from "../plugin/savannah/src/keyboard.ts";
import { createStore } from "../plugin/savannah/src/store.ts";

function fileOf(text) {
  const file = { text, writes: 0, read: async () => file.text, write: async (next) => ((file.text = next), void file.writes++) };
  return file;
}

test("an empty file gives Savannah's defaults", () => {
  const settings = readSettings({});
  assert.equal(settings.navIconSize, 13.5);
  assert.deepEqual([settings.loadingGlow, settings.compactSitePanel], [true, true]);
  assert.equal(settings.typing.speed, 1);
  assert.deepEqual([settings.spoof.platform, settings.spoof.browser, settings.spoof.sites], ["win64", "chrome", []]);
  const off = Object.entries(settings.spoof.features).filter(([, on]) => !on).map(([name]) => name);
  assert.deepEqual(off.sort(), ["resolutionLock", "stayActive"]);
  assert.equal(Object.keys(settings.spoof.features).length, 13);
});

test("every switch is on until turned off, under the name native code reads", () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
  const native = read("../src/theme.rs");
  const ofPrograms = { terminalNeverAsks: ["../terminal/Agents.swift", "../terminal/program/src/agents.rs"] };
  for (const name of SWITCHES) {
    assert.deepEqual([readSettings({})[name], readSettings({ [name]: false })[name]], [true, false]);
    for (const path of ofPrograms[name] ?? []) assert.ok(read(path).includes(`"${name}"`), `${path} ${name}`);
    if (!ofPrograms[name] && name !== "terminal") assert.ok(native.includes(`flag("${name}")`), name);
  }
});

test("only on Windows the terminal is off until turned on", () => {
  const on = (doc, windows) => readSettings(doc, windows).terminal;
  assert.deepEqual([on({}, false), on({}, true)], [true, false]);
  for (const chosen of [true, false]) assert.deepEqual([on({ terminal: chosen }, false), on({ terminal: chosen }, true)], [chosen, chosen]);
  assert.equal(readSettings({}, true).terminalNeverAsks, true);
  const native = readFileSync(new URL("../src/theme.rs", import.meta.url), "utf8");
  assert.ok(native.includes('doc.get("terminal").and_then(Value::as_bool).unwrap_or(!cfg!(windows))'));
});

test("every slider has the range and standard native code has", () => {
  const native = readFileSync(new URL("../src/theme.rs", import.meta.url), "utf8");
  for (const [name, { min, max, standard }] of Object.entries(NUMBERS)) {
    const same = [min, max, standard].map((value) => value.toFixed(1)).join(", ");
    assert.ok(native.includes(`number("${name}", ${same})`), name);
    const read = (value) => readSettings({ [name]: value })[name];
    assert.deepEqual([read(undefined), read(-1), read(9999), read("x")], [standard, min, max, standard]);
  }
});

test("values are read as the native side reads them", () => {
  const size = (navIconSize) => readSettings({ navIconSize }).navIconSize;
  assert.deepEqual([size(2), size(99), size(null), size("big")], [8, 24, null, null]);
  assert.equal(readSettings({ loadingGlow: "no" }).loadingGlow, true);
  assert.deepEqual(readSettings({ spoof: { sites: [{ host: "A.com" }, { host: "" }, 3] } }).spoof.sites, [{ host: "a.com", subdomains: false }]);
  assert.deepEqual([0, 0.01, 50, "x"].map((speed) => readSettings({ typing: { speed } }).typing.speed), [1, 0.1, 10, 1]);
  assert.equal(readSettings({ spoof: { platform: "beos" } }).spoof.platform, "win64");
});

test("a site covers its subdomains only when it says so", () => {
  const settings = readSettings({ spoof: { sites: [{ host: "Example.com", subdomains: true }, { host: "one.test" }] } });
  const on = (url) => spoofs(settings, url);
  assert.ok(on("https://example.com/a?b") && on("http://a.b.EXAMPLE.com:80/") && on("https://one.test"));
  assert.ok(!on("https://notexample.com") && !on("https://a.one.test") && !on("ardia://settings"));
  assert.ok(!on("https://example.com@evil.test/"));
});

test("a site covered by a parent rule needs the site list", () => {
  const settings = readSettings({ spoof: { sites: [{ host: "a.test", subdomains: true }, { host: "b.test" }] } });
  assert.equal(inheritedSite(settings, "x.a.test"), true);
  for (const host of ["a.test", "xa.test", "x.b.test"]) assert.equal(inheritedSite(settings, host), false);
});

test("only affected pages need to reload after spoof settings change", () => {
  const sites = [{ host: "a.test" }];
  const before = readSettings({ spoof: { sites } });
  const changed = (spoof, url = "https://a.test") => spoofChanged(before, readSettings({ spoof }), url);
  assert.equal(changed({}), true);
  assert.equal(changed({ sites: [...sites, { host: "b.test" }] }), false);
  assert.equal(changed({ sites: [...sites, { host: "b.test" }] }, "https://b.test"), true);
  assert.equal(changed({ sites, browser: "edge" }), true);
  assert.equal(changed({ sites, features: { osPlatform: false } }), true);
  assert.equal(changed({ sites, browser: "edge" }, "https://b.test"), false);
  assert.equal(spoofChanged(before, before, "https://a.test"), false);
});

test("Tab skips disabled controls and keys reach only the selected control", () => {
  let index = -1;
  const seen = [];
  function press(key, modifiers = {}) {
    const keys = keyboard(index, (next) => index = next);
    for (const name of ["first", "disabled", "last"]) keys.bind(name === "disabled", (key) => seen.push([name, key]));
    keys.onKeyDown({ key, modifiers });
  }
  press("space");
  press("tab");
  press("space");
  press("tab");
  press("left");
  press("tab", { shift: true });
  press("enter");
  press("right", { platform: true });
  press("escape");
  press("space");
  assert.deepEqual(seen, [["first", "space"], ["last", "left"], ["first", "enter"]]);
});

test("changes keep every key they don't touch", async () => {
  const file = fileOf('{"future":{"kept":1},"spoof":{"identity":"x","sites":[{"host":"A.test","note":7}]}}');
  const store = createStore(file);
  await store.ready;
  let told = 0;
  const off = store.onChange(() => told++);
  assert.ok(await store.update(setFeature("drm", false)));
  assert.ok(await store.update(setSite("a.test", true)));
  assert.ok(await store.update(setSite("b.test", false)));
  const doc = JSON.parse(file.text);
  assert.equal(doc.future.kept, 1);
  assert.equal(doc.spoof.identity, "x");
  assert.deepEqual(doc.spoof.sites, [{ host: "A.test", note: 7, subdomains: true }, { host: "b.test", subdomains: false }]);
  assert.equal(store.get().spoof.features.drm, false);
  assert.equal(told, 3);
  await store.update(setSite("a.test", null));
  assert.deepEqual(store.get().spoof.sites, [{ host: "b.test", subdomains: false }]);
  off();
  await store.update(setFeature("drm", true));
  assert.equal(told, 4);
});

test("a change starts from what native code wrote meanwhile", async () => {
  const file = fileOf(null);
  const store = createStore(file);
  file.text = '{"navIconSize":20}';
  await store.update(setFeature("keyboard", false));
  assert.equal(JSON.parse(file.text).navIconSize, 20);
});

test("each profile's choice of theme editor, which only native code reads, is kept", async () => {
  const editors = { colorWheel: false, wheelProfiles: { work: true, home: false } };
  const file = fileOf(JSON.stringify(editors));
  await createStore(file).update(setFeature("drm", false));
  const { colorWheel, wheelProfiles } = JSON.parse(file.text);
  assert.deepEqual({ colorWheel, wheelProfiles }, editors);
});

test("a profile's agents keep the order they were used in", async () => {
  const file = fileOf('{"terminalAgents":{"work":["codex","claude"],"home":["vi",3,"agy"],"odd":"claude"}}');
  const store = createStore(file);
  await store.ready;
  assert.deepEqual(store.get().terminalAgents, { work: ["codex", "claude"], home: ["agy"], odd: [] });
  await store.update(setAgent("work", "agy", true));
  await store.update(setAgent("work", "codex", false));
  await store.update(setAgent("new", "claude", true));
  assert.deepEqual(store.get().terminalAgents, { work: ["claude", "agy"], home: ["agy"], odd: [], new: ["claude"] });
});

test("a broken file changes nothing and is never overwritten", async () => {
  const file = fileOf('{"navIconSize":20}');
  const store = createStore(file);
  await store.ready;
  for (const broken of ["{ half", "", "[]", "null"]) {
    file.text = broken;
    await store.reload();
    assert.equal(store.get().navIconSize, 20);
    assert.equal(await store.update((doc) => (doc.navIconSize = 9)), false);
    assert.equal(file.text, broken);
  }
  file.read = async () => Promise.reject(new Error("no access"));
  assert.equal(await store.update((doc) => (doc.navIconSize = 9)), false);
  assert.equal(file.writes, 0);
});

test("text splits into whole characters and none are lost", () => {
  const text = "Hé\tб\n日👩‍👩‍👧‍👦👍🏽🇭🇺e\u0301❤️1️⃣";
  const characters = charactersOf(text);
  assert.equal(characters.join(""), text);
  assert.deepEqual(characters, ["H", "é", "\t", "б", "\n", "日", "👩‍👩‍👧‍👦", "👍🏽", "🇭🇺", "e\u0301", "❤️", "1️⃣"]);
  assert.deepEqual(charactersOf("a\r\nb\rc\u0007"), ["a", "\n", "b", "\n", "c"]);
  assert.deepEqual(charactersOf(""), []);
});

test("delays follow the character and the speed", () => {
  const steady = (at) => () => at;
  assert.equal(delayAfter("a", 1, steady(0.5)), 53);
  assert.equal(delayAfter(".", 1, steady(0.999)), 180);
  assert.equal(delayAfter(" ", 2, steady(0.5)), 40);
  assert.equal(delayAfter("a", 1, steady(0)), 80);
  for (let n = 0; n < 2000; n++) {
    const delay = delayAfter("a", 1);
    assert.ok(delay >= 30 && delay <= 195, `${delay}`);
  }
});

test("plain characters have a key and the rest go in as text", () => {
  for (let code = 32; code < 127; code++) {
    const character = String.fromCharCode(code);
    assert.equal(keyFor(character)?.text, character);
  }
  assert.deepEqual(keyFor("A"), { key: "A", code: "KeyA", keyCode: 65, shift: true, text: "A" });
  assert.deepEqual(keyFor("?"), { key: "?", code: "Slash", keyCode: 191, shift: true, text: "?" });
  assert.equal(keyFor("\n").shift, true);
  for (const other of ["é", "日", "👍🏽", "\t", "1️⃣"]) assert.equal(keyFor(other), null, other);
});

test("a held shortcut counts once", () => {
  let now = 0;
  const first = firstPress(() => now);
  const at = (time) => ((now = time), first());
  assert.deepEqual([at(0), at(500), at(530), at(1000), at(1700)], [true, false, false, false, true]);
});

const awake = { url: "https://a.test/", loading: false, asleep: false, discarded: false, unloaded: false };

function reloading(tab = { ...awake }) {
  const host = { tab, typed: false, timers: [], reloaded: 0 };
  const reloads = createReloads({
    every: (milliseconds, run) => {
      const timer = { milliseconds, run, on: true };
      host.timers.push(timer);
      return () => (timer.on = false);
    },
    tab: () => host.tab,
    typed: async () => (typeof host.typed === "function" ? host.typed() : host.typed),
    reload: () => host.reloaded++,
  });
  const tick = async () => {
    host.timers.filter((timer) => timer.on).forEach((timer) => timer.run());
    await new Promise(setImmediate);
  };
  return { host, reloads, tick };
}

test("the page menu and commands offer the same times, separately for each tab", () => {
  const { contributes } = JSON.parse(readFileSync(new URL("../plugin/savannah/plugin.json", import.meta.url)));
  const commands = contributes.commands.map(({ id }) => id).filter((id) => id.startsWith("savannah.reload."));
  assert.deepEqual(intervals.map(([id]) => "savannah.reload." + id).sort(), commands.sort());
  const linux = readFileSync(new URL("../plugin/savannah/ext/menu.js", import.meta.url), "utf8").match(/for \(const id of (\[.*?\])/)[1];
  assert.deepEqual(JSON.parse(linux).sort(), intervals.map(([id]) => id).sort());
  const { reloads } = reloading();
  reloads.set("a", 15);
  reloads.set("b", 30);
  reloads.set("b", null);
  assert.equal(reloads.minutes("a"), 15);
  assert.equal(reloads.minutes("b"), null);
});

test("a tab reloads on time until told not to", async () => {
  const { host, reloads, tick } = reloading();
  reloads.set("t", 5);
  assert.equal(host.timers[0].milliseconds, 300_000);
  await tick();
  assert.equal(host.reloaded, 1);
  reloads.set("t", 1);
  assert.deepEqual([host.timers[0].on, host.timers[1].on, reloads.minutes("t")], [false, true, 1]);
  reloads.set("t", null);
  await tick();
  assert.deepEqual([host.reloaded, reloads.minutes("t")], [1, null]);
});

test("a tab asleep, loading, gone or with typed text is left alone", async () => {
  for (const state of ["asleep", "discarded", "unloaded", "loading"]) assert.ok(!mayReload({ ...awake, [state]: true }), state);
  assert.ok(!mayReload(null) && mayReload(awake));
  const { host, reloads, tick } = reloading();
  reloads.set("t", 1);
  host.typed = true;
  await tick();
  host.typed = () => Promise.reject(new Error("no answer"));
  await tick();
  host.typed = () => ((host.tab = { ...awake, url: "https://b.test/" }), false);
  await tick();
  host.typed = () => (reloads.set("t", 1), false);
  await tick();
  assert.equal(host.reloaded, 0);
});
