import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";
import { hostOf, inheritedSite, readSettings, setSite, spoofs } from "../plugin/savannah/src/schema.ts";

// `savannah/LAWS.md` names every test here. What it says and what is checked can't part.

const ours = new URL("../", import.meta.url);
const read = (path) => readFileSync(new URL(path, ours), "utf8");
const files = (folder, kind) =>
  readdirSync(new URL(folder, ours), { recursive: true })
    .map((name) => folder + String(name).replaceAll("\\", "/"))
    .filter((name) => kind.test(name) && !/\/(target|node_modules|zig-out)\//.test(name))
    .sort();

const worker = vm.createContext({ URL });
for (const file of ["model.js", "rules.js"]) vm.runInContext(read(`plugin/savannah/ext/${file}`), worker);
const { normalize, matches, options, siteTyped } = worker.savannahModel;
const cases = JSON.parse(read("test/fixtures/settings-cases.json"));

/** Whether each reader has Spoof Mode on for `url`. The last is what the engine is given for headers. */
function answers(sites, url) {
  const known = normalize({ sites });
  const rules = worker.navigationRules(known.sites, options(known, "150").identity);
  return {
    plugin: spoofs(readSettings({ spoof: { sites } }), url),
    worker: matches(known.sites, url),
    headers: rules.some(({ condition }) => new RegExp(condition.regexFilter).test(new URL(url).href)),
  };
}

/** Every list of up to `most` of `items`, in every order. */
function lists(items, most) {
  const all = [[]];
  for (const list of all) if (list.length < most) for (const item of items) all.push([...list, item]);
  return all;
}

const HOSTS = ["a.test", "www.a.test", "x.www.a.test", "b.test", "nota.test"];
const RULES = [
  3,
  { host: "" },
  { host: "A.test." },
  ...HOSTS.slice(0, 4).flatMap((host) => [{ host, subdomains: true, kept: 1 }, { host, subdomains: false }]),
];

test("the shared cases read as they say", () => {
  for (const { name, document, reads } of cases.documents) {
    const settings = readSettings(document);
    for (const [key, value] of Object.entries(reads)) assert.equal(settings[key], value, `${name}: ${key}`);
  }
  for (const { name, sites, on, off } of cases.sites) {
    for (const [urls, expected] of [[on, true], [off, false]]) {
      for (const url of urls) {
        assert.deepEqual(answers(sites, url), { plugin: expected, worker: expected, headers: expected }, `${name}: ${url}`);
      }
    }
  }
});

test("every reader has Spoof Mode on for the same pages", () => {
  for (const sites of lists(RULES, 2)) {
    for (const host of HOSTS) {
      const { plugin, worker, headers } = answers(sites, `https://${host}/`);
      assert.ok(plugin === worker && worker === headers, `${JSON.stringify(sites)} ${host}`);
    }
  }
});

test("a site turned on is on, one turned off is off unless its parent has it, and no other changes", () => {
  for (const sites of lists(RULES, 3)) {
    for (const host of HOSTS) {
      for (const on of [true, false]) {
        const doc = { future: 1, spoof: { browser: "edge", sites: structuredClone(sites) } };
        const before = readSettings(doc);
        setSite(host, on ? false : null)(doc);
        const after = readSettings(doc);
        const said = `${JSON.stringify(sites)} ${host} ${on}`;
        assert.equal(spoofs(after, `https://${host}/`), on || inheritedSite(before, host), said);
        const others = (settings) => settings.spoof.sites.filter((site) => site.host !== host);
        assert.deepEqual(others(after), others(before), said);
        assert.deepEqual([doc.future, doc.spoof.browser], [1, "edge"]);
      }
    }
  }
});

test("a site typed in Settings is one every reader takes, under the page's own name", () => {
  for (const typed of ["Example.com", "https://www.example.com/a", "müller.de", "127.0.0.1:80", "http://[::1]:3000/", "localhost"]) {
    const host = siteTyped(typed);
    const url = `https://${host}/`;
    assert.equal(hostOf(url), host, typed);
    assert.deepEqual(answers([{ host }], url), { plugin: true, worker: true, headers: true }, typed);
  }
});

test("the page's script starts with the switches the settings show", () => {
  const shown = readSettings({}).spoof;
  const { features, platform, browser } = normalize();
  const native = ["onLinux", "onWindows", "shareAsTab"];
  const used = Object.fromEntries(Object.entries(features).filter(([name]) => !native.includes(name)));
  assert.deepEqual(used, shown.features);
  assert.deepEqual([platform, browser], [shown.platform, shown.browser]);
  const flags = files("plugin/savannah/ext/flags/", /\.js$/).map((name) => name.match(/(\w+)\.js$/)[1]);
  for (const name of Object.keys(features)) assert.ok(flags.includes(name), `ext/flags/${name}.js`);
});

/** Rust without its tests, comments and texts. */
function shipped(path) {
  const [code] = read(path).split(/^ *#\[cfg\(test\)\]\n *(?:pub )?mod \w+ \{/m);
  return code.replace(/^\s*\/\/.*$/gm, "").replace(/"(?:[^"\\\n]|\\.)*"/g, '""');
}
const rust = files("", /\.rs$/).filter((path) => !/(^|\/)(tests?|laws)(\/|\.rs$)/.test(path));

test("no shipped Rust can stop the browser on purpose", () => {
  assert.ok(rust.length > 25);
  for (const path of rust) {
    const found = shipped(path).match(/\.unwrap\(\)|\.expect\(|\b(panic|unreachable|todo|unimplemented|dbg|assert(_eq|_ne)?)!/);
    assert.equal(found, null, `${path}: ${found?.[0]}`);
  }
});

test("nothing of ours asks Ardia for a page's site, which drops its www.", () => {
  for (const path of rust) assert.doesNotMatch(shipped(path), /\bhost_of\b/, path);
});

test("unsafe code is only where another language is called", () => {
  const known = [
    "src/terminal.rs",
    "src/ui/terminal/native.rs",
    "terminal/program/src/main.rs",
    "terminal/program/src/session.rs",
    "terminal/program/src/terminal.rs",
    "terminal/program/src/unix.rs",
    "terminal/program/src/vt.rs",
    "terminal/program/src/windows.rs",
    "windows/launch.rs",
  ];
  assert.deepEqual(rust.filter((path) => /\bunsafe\b/.test(shipped(path))), known);
  for (const root of ["src/theme.rs", "src/ui/mod.rs", "src/app.rs"]) {
    assert.match(read(root), /^#!\[deny\(unsafe_code, unused_must_use, unreachable_patterns\)\]$/m, root);
  }
});

test("a patch is short, and those that are longer only get shorter", () => {
  // Those that were longer before this was a law, with the most lines they may add. Only ever make these less.
  const longer = {
    "70-pop-ups": 32,
    "75-new-tab-bar": 66,
    "97-icons": 102,
    "97-windows-look": 58,
    // Not on main yet: stack/windows-terminal and stack/icon-after-quit.
    "98-page-keys": 37,
    "99-icon-after-quit": 78,
  };
  for (const path of files("patches/", /\.patch$/)) {
    const name = path.match(/([^/]+)\.patch$/)[1];
    const added = read(path).match(/^\+(?!\+\+ ).*$/gm) ?? [];
    const most = longer[name] ?? 16;
    assert.ok(added.length <= most, `${name} adds ${added.length} lines, and may add ${most}. Put the code in savannah/src.`);
  }
});

test("every law names checks that exist, and every check here is in a law", () => {
  const laws = read("LAWS.md");
  const named = [...laws.matchAll(/^- Check: `([^`]+)`, in \[[^\]]+\]\(([^)]+)\)$/gm)];
  const sections = laws.match(/^## \d+\. /gm);
  assert.deepEqual(sections, sections.map((_, index) => `## ${index + 1}. `));
  for (const law of laws.split(/^## \d+\. /m).slice(1)) {
    assert.match(law, /^- Check: /m, `“${law.split("\n")[0]}” has no check`);
  }
  assert.equal(named.length, laws.match(/^- Check: /gm).length, "a check is written in another way");
  for (const [, name, path] of named) {
    const there = path.endsWith(".rs")
      ? new RegExp(`#\\[(gpui::)?test\\]\\s+(#\\[[^\\]]+\\]\\s+)*fn ${name}\\(`).test(read(path))
      : path.endsWith(".sh")
        ? read(path).includes(`\n${name}() {`)
        : read(path).includes(`test("${name}"`);
    assert.ok(there, `${path} has no test “${name}”`);
  }
  const here = [...read("test/laws.test.mjs").matchAll(/^test\("([^"]+)"/gm)].map(([, name]) => name);
  for (const name of here) assert.ok(named.some(([, law]) => law === name), `“${name}” is in no law`);
});
