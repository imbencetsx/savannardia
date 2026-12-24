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
  const linux = vm.createContext({ URL, navigator: { platform: "Linux x86_64" } });
  vm.runInContext(source("model.js"), linux);
  const { identity } = linux.savannahModel.options(linux.savannahModel.normalize({ browser: "edge", features: { osPlatform: false } }), "152");
  assert.equal(identity.platform, "Linux x86_64");
  assert.match(identity.userAgent, /X11; Linux/);
  const spoof = linux.savannahModel.normalize({ shareAs: "tab" });
  assert.deepEqual([spoof.features.onLinux, spoof.features.shareAsTab, normalize({ shareAs: "tab" }).features.shareAsTab], [true, true, false]);
  assert.ok(files(spoof).includes("flags/onLinux.js") && files(spoof).includes("flags/shareAsTab.js"));
});

test("Windows preserves its native identity and uses the Chromium share picker", () => {
  const host = vm.createContext({ URL, navigator: { platform: "Win32" } });
  vm.runInContext(source("model.js"), host);
  const spoof = host.savannahModel.normalize({ platform: "macos64", browser: "edge", features: { osPlatform: false }, shareAs: "tab" });
  const { identity } = host.savannahModel.options(spoof, "152");
  assert.equal(identity.platform, "Win32");
  assert.match(identity.userAgent, /Windows NT/);
  assert.ok(files(spoof).includes("flags/onWindows.js") && files(spoof).includes("flags/shareAsTab.js"));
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

test("a shared tab passes for a screen, or for a tab, and its real source stays hidden", async () => {
  const real = "web-contents-media-stream://7:3";
  class MediaStreamTrack {
    constructor(kind) {
      this.kind = kind;
    }
    get label() {
      return "own";
    }
    getSettings() {
      return { deviceId: real, ...(this.kind === "video" && { displaySurface: "browser" }) };
    }
    getCapabilities() {
      return this.getSettings();
    }
    getConstraints() {
      return { deviceId: { exact: real }, frameRate: 30 };
    }
    clone() {
      return new this.constructor(this.kind);
    }
    stop() {}
    addEventListener() {}
  }
  class BrowserCaptureMediaStreamTrack extends MediaStreamTrack {}
  class MediaStream {
    tracks = [new BrowserCaptureMediaStreamTrack("video"), new MediaStreamTrack("audio")];
    getTracks() {
      return this.tracks;
    }
    getVideoTracks() {
      return this.tracks.slice(0, 1);
    }
    clone() {}
  }
  class MediaDevices {
    async getDisplayMedia() {
      return new MediaStream();
    }
  }
  const w = { MediaStreamTrack, BrowserCaptureMediaStreamTrack, MediaStream, MediaDevices, isSecureContext: true };
  w.top = w;
  let refreshed = 0;
  const capture = { tracks: new WeakMap(), active: new Set() };
  const patch = (object, name, descriptor) => Object.defineProperty(object, name, { configurable: true, ...descriptor });
  const page = vm.createContext({ savannahPage: {} });
  vm.runInContext(source("page/sharing.js"), page);
  page.savannahPage.sharing({ w, opt: { screenshare: true }, patch, capture, refresh: () => refreshed++, cleanups: new Set() });
  const share = async (report) => {
    capture.report = report;
    return (await new MediaDevices().getDisplayMedia()).getTracks();
  };

  const [video, audio] = await share(undefined);
  assert.deepEqual([video.label, video.constructor, audio.label], ["screen:0:0", MediaStreamTrack, "System Audio"]);
  assert.deepEqual({ ...video.getSettings() }, { deviceId: "screen:0:0", displaySurface: "monitor" });
  assert.equal("displaySurface" in audio.getSettings(), false);
  assert.equal(video.clone().label, "screen:0:0");
  const [tab] = await share("browser");
  assert.deepEqual([tab.constructor, tab.getSettings().displaySurface], [BrowserCaptureMediaStreamTrack, "browser"]);
  for (const track of [video, audio, tab])
    assert.equal(JSON.stringify([track.getSettings(), track.getCapabilities(), track.getConstraints()]).includes(real), false);
  // On Linux the window is Chromium's: it offers everything, and the settings say what to report.
  let asked, handle;
  MediaDevices.prototype.setCaptureHandleConfig = (config) => (handle = config.handle ?? handle);
  BrowserCaptureMediaStreamTrack.prototype.getCaptureHandle = () => ({ handle });
  delete MediaDevices.prototype.getDisplayMedia;
  MediaDevices.prototype.getDisplayMedia = async (options) => ((asked = options), new MediaStream());
  const linux = { tracks: new WeakMap(), active: new Set() };
  const opt = { screenshare: true, shareAsTab: true, onLinux: true };
  const there = { ...w, location: { origin: "https://a.example" } };
  there.top = there;
  page.savannahPage.sharing({ w: there, opt, patch, capture: linux, refresh() {}, cleanups: new Set() });
  const [picked] = (await new MediaDevices().getDisplayMedia()).getTracks();
  assert.equal(asked.preferCurrentTab, false);
  assert.equal(picked.getSettings().displaySurface, "browser");
  assert.ok(linux.tracks.get(picked).ownTab);
  const untouched = new MediaStreamTrack("video");
  assert.deepEqual([untouched.label, untouched.getConstraints().deviceId.exact], ["own", real]);

  const before = refreshed;
  for (const track of [...capture.active]) track.stop();
  assert.deepEqual([capture.active.size, refreshed], [0, before + 1]);
});
