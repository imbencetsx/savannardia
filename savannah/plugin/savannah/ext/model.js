// Shared by the service worker and the page at document_start.
globalThis.savannahModel = (() => {
  const defaults = {
    focusVisibility: true,
    fullscreen: true,
    resolutionLock: false,
    keyboard: true,
    clipboardEvents: true,
    rightClick: true,
    selection: true,
    screenshare: true,
    screenshareCursor: true,
    drm: true,
    osPlatform: true,
    browserIdentity: true,
    stayActive: false,
  };
  const platforms = {
    win64: ["Windows NT 10.0; Win64; x64", "Win32", "Windows", "15.0.0", "Windows"],
    linux64: ["X11; Linux x86_64", "Linux x86_64", "Linux", "6.6.0", "X11"],
    macos64: ["Macintosh; Intel Mac OS X 10_15_7", "MacIntel", "macOS", "14.5.0", "Macintosh"],
  };
  // True in the worker only: a page learns it as a flag, since its own answer may be changed already.
  const onLinux = !!globalThis.navigator?.platform?.startsWith("Linux");
  const onWindows = !!globalThis.navigator?.platform?.startsWith("Win");
  function normalize(input = {}) {
    const features = {};
    for (const [name, fallback] of Object.entries(defaults)) {
      const value = input.features?.[name];
      features[name] = typeof value === "boolean" ? value : fallback;
    }
    features.onLinux = onLinux;
    features.onWindows = onWindows;
    features.shareAsTab = (onLinux || onWindows) && input.shareAs === "tab";
    const sites = [];
    for (const site of Array.isArray(input.sites) ? input.sites : []) {
      if (typeof site?.host !== "string") continue;
      const host = site.host
        .trim()
        .toLowerCase()
        .replace(/\.+$/, "");
      if (!/^(?:[a-z0-9_-]+\.)*[a-z0-9_-]+$|^\[[a-f0-9:.]+\]$/.test(host)) continue;
      try {
        if (new URL("https://" + host).hostname !== host) continue;
      } catch {
        continue;
      }
      sites.push({ host, subdomains: site.subdomains === true });
    }
    return {
      sites,
      features,
      platform: Object.hasOwn(platforms, input.platform) ? input.platform : "win64",
      browser: ["chrome", "edge", "firefox", "safari"].includes(input.browser) ? input.browser : "chrome",
    };
  }
  function siteTyped(text) {
    const input = text.trim();
    try {
      const url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(input) ? input : "https://" + input);
      const host = /^https?:$/.test(url.protocol) && normalize({ sites: [{ host: url.hostname }] }).sites[0]?.host;
      // One word is more likely half a name than a machine on the network; the panel can add those.
      if (host && (/[.[]/.test(host) || host === "localhost")) return host;
    } catch {}
    return null;
  }
  function matches(sites, url) {
    try {
      const { protocol, hostname } = new URL(url);
      const host = hostname.replace(/\.+$/, "");
      return (
        /^https?:$/.test(protocol) &&
        sites.some((s) => host === s.host || (s.subdomains && host.endsWith("." + s.host)))
      );
    } catch {
      return false;
    }
  }
  function options({ features, platform, browser }, major) {
    if (!features.osPlatform) platform = features.onLinux ? "linux64" : features.onWindows ? "win64" : "macos64";
    if (!features.browserIdentity) browser = "chrome";
    const [token, nav, uadPlatform, platformVersion, os] = platforms[platform];
    const fullVersion = major + ".0.0.0";
    const safari = browser === "safari",
      firefox = browser === "firefox",
      edge = browser === "edge";
    const hasUad = !safari && !firefox;
    const prefix = "Mozilla/5.0 (" + token;
    const userAgent = firefox
      ? prefix.replace("10_15_7", "10.15") + "; rv:135.0) Gecko/20100101 Firefox/135.0"
      : safari
        ? prefix + ") AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.3 Safari/605.1.15"
        : prefix +
          ") AppleWebKit/537.36 (KHTML, like Gecko) Chrome/" +
          fullVersion +
          " Safari/537.36" +
          (edge ? " Edg/" + fullVersion : "");
    const brands = [
      { brand: "Chromium", version: major },
      { brand: edge ? "Microsoft Edge" : "Google Chrome", version: major },
      { brand: "Not(A:Brand", version: "24" },
    ];
    const identity =
      features.osPlatform || features.browserIdentity
        ? {
            userAgent,
            platform: nav,
            appVersion: firefox ? "5.0 (" + os + ")" : userAgent.slice(8),
            vendor: safari ? "Apple Computer, Inc." : firefox ? "" : "Google Inc.",
            hasUad,
            hasChromeObject: hasUad,
            uadPlatform,
            platformVersion,
            brands,
            fullVersion,
            fullVersionList: brands.map((b) => ({ ...b, version: b.version + ".0.0.0" })),
          }
        : null;
    const drm = safari
      ? ["com.apple.fps", "com.apple.fps.1_0", "com.apple.fps.2_0", "com.apple.fps.3_0"]
      : ["com.widevine.alpha", "org.w3.clearkey"];
    if (edge && platform === "win64")
      drm.push(
        "com.microsoft.playready",
        "com.microsoft.playready.recommendation",
        "com.microsoft.playready.recommendation.3000",
      );
    return {
      ...features,
      identity,
      drm: features.drm ? drm : null,
      idleDetectionHosts: ["teams.microsoft.com", "teams.cloud.microsoft"],
    };
  }
  return { normalize, matches, options, siteTyped };
})();
