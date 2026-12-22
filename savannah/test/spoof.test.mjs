import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
const source = (name) => readFileSync(new URL("../plugin/savannah/ext/" + name, import.meta.url), "utf8");
const sandbox = vm.createContext({ URL });
for (const file of ["model.js", "rules.js"]) vm.runInContext(source(file), sandbox);
const { normalize, options, matches, siteTyped } = sandbox.savannahModel;
const { headers, navigationRules, files } = sandbox;

test("a site can be typed as a name or a whole address", () => {
  assert.equal(siteTyped(" Example.com "), "example.com");
  assert.equal(siteTyped("https://me@www.example.com:8080/a?b#c"), "www.example.com");
  assert.equal(siteTyped("localhost:3000"), "localhost");
  for (const wrong of ["", "example", "two words.com", "ftp://example.com", "a..b"]) assert.equal(siteTyped(wrong), null, wrong);
});

test("pasted international sites match the browser's canonical host", () => {
  for (const input of ["müller.de", "MÜLLER.de:8443/path", "https://müller.de/a?x", "例子.测试"]) {
    const url = new URL(input.startsWith("https:") ? input : "https://" + input);
    const host = siteTyped(input);
    assert.equal(host, url.hostname);
    assert.ok(matches(normalize({ sites: [{ host }] }).sites, url.href));
  }
  assert.equal(siteTyped("https://müller.de:99999"), null);
});

test("site and navigation header rules agree at domain boundaries", () => {
  const { sites } = normalize({
    sites: [{ host: "Example.COM." }, { host: "foo.test", subdomains: true }, { host: "*" }],
  });
  const rules = navigationRules(sites, options(normalize(), "149").identity);
  assert.equal(sites.length, 2);
  for (const [url, expected] of [
    ["https://example.com:8899/", true],
    ["https://example.com./", true],
    ["http://a.example.com/", false],
    ["https://foo.test/", true],
    ["https://a.b.foo.test/", true],
    ["https://notfoo.test/", false],
    ["https://foo.test.evil/", false],
    ["file://foo.test/", false],
    ["https://foo.test@other.test/", false],
  ]) {
    assert.equal(matches(sites, url), expected, url);
    assert.equal(
      rules.some((r) => new RegExp(r.condition.regexFilter).test(url)),
      expected,
      url,
    );
  }
});

test("default Chrome and Edge headers use the engine major and matching brands", () => {
  for (const browser of [undefined, "edge"]) {
    const o = options(normalize({ browser }), "151");
    const id = o.identity;
    assert.equal(id.platform, "Win32");
    assert.match(id.userAgent, /Chrome\/151\.0\.0\.0/);
    assert.equal(id.userAgent.includes("Edg/151"), browser === "edge");
    assert.equal(o.drm.includes("com.microsoft.playready"), browser === "edge");
    const values = Object.fromEntries(headers(id).map((h) => [h.header, h.value]));
    assert.equal(values["User-Agent"], id.userAgent);
    assert.equal(values["Sec-CH-UA-Platform"], '"Windows"');
    assert.ok(values["Sec-CH-UA"].includes('"' + id.brands[1].brand + '";v="151"'));
    assert.equal(o.resolutionLock, false);
    assert.equal(o.stayActive, false);
  }
});

test("Firefox and Safari remove all Chromium hints", () => {
  for (const browser of ["firefox", "safari"]) {
    const { identity } = options(normalize({ browser, platform: "linux64" }), "160");
    assert.equal(identity.platform, "Linux x86_64");
    assert.equal(identity.hasChromeObject, false);
    assert.equal(identity.hasUad, false);
    assert.equal(identity.userAgent.includes("Chrome/"), false);
    assert.ok(
      headers(identity)
        .slice(1)
        .every((h) => h.operation === "remove" && !("value" in h)),
    );
  }
});

test("independent identity switches preserve native defaults", () => {
  const input = { browser: "edge", features: { osPlatform: false } };
  assert.equal(options(normalize(input), "152").identity.platform, "MacIntel");
  input.features.browserIdentity = false;
  assert.equal(options(normalize(input), "152").identity, null);
  assert.equal(navigationRules([{ host: "example.com" }], null).length, 0);
});

test("document-start files reconstruct switches without asynchronous storage", () => {
  for (const browser of ["chrome", "firefox", "safari", "edge"]) {
    const config = normalize({
      browser,
      platform: "macos64",
      features: { keyboard: false, resolutionLock: true, stayActive: true },
    });
    const ctx = vm.createContext({});
    for (const file of files(config)) {
      const script = new vm.Script(source(file));
      if (file !== "page/install.js") script.runInContext(ctx);
    }
    const page = ctx.savannahPage;
    for (const [name, value] of Object.entries(config.features)) assert.equal(!!page.features[name], value);
    assert.equal(page.browser, browser);
    assert.equal(page.platform, "macos64");
  }
});
