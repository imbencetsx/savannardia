function headers(identity) {
  const list = (brands) => brands.map((b) => '"' + b.brand + '";v="' + b.version + '"').join(", ");
  const hints = {
    "": list(identity.brands),
    "-Platform": JSON.stringify(identity.uadPlatform),
    "-Mobile": "?0",
    "-Arch": '"x86"',
    "-Bitness": '"64"',
    "-Model": '""',
    "-WoW64": "?0",
    "-Form-Factors": '"Desktop"',
    "-Platform-Version": JSON.stringify(identity.platformVersion),
    "-Full-Version": JSON.stringify(identity.fullVersion),
    "-Full-Version-List": list(identity.fullVersionList),
  };
  return [
    { header: "User-Agent", operation: "set", value: identity.userAgent },
    ...Object.entries(hints).map(([suffix, value]) => {
      const header = "Sec-CH-UA" + suffix;
      return identity.hasUad ? { header, operation: "set", value } : { header, operation: "remove" };
    }),
  ];
}

function navigationRules(sites, identity) {
  if (!identity) return [];
  return sites.map(({ host, subdomains }, index) => ({
    id: index + 1,
    action: { type: "modifyHeaders", requestHeaders: headers(identity) },
    condition: {
      resourceTypes: ["main_frame"],
      regexFilter:
        "^https?://([^/?#@]*@)?" + (subdomains ? "([^. /:]+\\.)*" : "") + host.replace(/[.\[\]]/g, "\\$&") + "\\.?(:[0-9]+)?/",
    },
  }));
}

// Registered scripts accept file names only. Include just the active switches
// so even the first inline page script gets the saved settings synchronously.
function files({ features, browser, platform }) {
  return [
    "page/start.js",
    "model.js",
    "flags/" + browser + ".js",
    "flags/" + platform + ".js",
    ...Object.keys(features)
      .filter((k) => features[k])
      .map((k) => "flags/" + k + ".js"),
    "page/identity.js",
    "page/fullscreen.js",
    "page/selection.js",
    "page/sharing.js",
    "page/drm.js",
    "page/presence.js",
    "page/install.js",
  ];
}
