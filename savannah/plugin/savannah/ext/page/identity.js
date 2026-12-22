globalThis.savannahPage.identity = ({ w, opt, patch }) => {
  const identity = opt.identity;
  if (identity) {
    for (const object of [w.Navigator.prototype, w.navigator]) {
      patch(object, "userAgent", { get: () => identity.userAgent });
      patch(object, "appVersion", { get: () => identity.appVersion });
      patch(object, "platform", { get: () => identity.platform });

      patch(object, "vendor", { get: () => identity.vendor });
    }
    if (!identity.hasUad) {
      if ("userAgentData" in w.navigator) patch(w.Navigator.prototype, "userAgentData", { get: () => undefined });
    } else {
      const brands = identity.brands;
      const data = {
        brands,
        mobile: false,
        platform: identity.uadPlatform,
        async getHighEntropyValues(hints = []) {
          const values = { brands, mobile: false, platform: identity.uadPlatform };
          if (hints.includes("platformVersion")) values.platformVersion = identity.platformVersion;
          if (hints.includes("architecture")) values.architecture = "x86";
          if (hints.includes("formFactors")) values.formFactors = ["Desktop"];
          if (hints.includes("model")) values.model = "";
          if (hints.includes("uaFullVersion")) values.uaFullVersion = identity.fullVersion;
          if (hints.includes("fullVersionList")) values.fullVersionList = identity.fullVersionList;
          if (hints.includes("bitness")) values.bitness = "64";
          if (hints.includes("wow64")) values.wow64 = false;
          return values;
        },
        toJSON() {
          return { brands, mobile: false, platform: identity.uadPlatform };
        },
      };
      patch(w.Navigator.prototype, "userAgentData", { get: () => data });
    }
    if (identity.hasChromeObject) {
      if (!w.chrome?.app) {
        const now = () => Date.now() / 1000;
        patch(w, "chrome", {
          writable: true,
          value: Object.assign({}, w.chrome, {
            app: {
              isInstalled: false,
              InstallState: { DISABLED: "disabled", INSTALLED: "installed", NOT_INSTALLED: "not_installed" },
              RunningState: { CANNOT_RUN: "cannot_run", READY_TO_RUN: "ready_to_run", RUNNING: "running" },
              getDetails: () => null,
              getIsInstalled: () => false,
              runningState: () => "cannot_run",
            },
            csi: () => ({}),
            loadTimes: () => ({
              requestTime: now() - 1,
              startLoadTime: now() - 1,
              commitLoadTime: now() - 0.8,
              finishDocumentLoadTime: now() - 0.5,
              firstPaintTime: now() - 0.6,
              firstPaintAfterLoadTime: 0,
              navigationType: "Other",
              wasFetchedViaSpdy: false,
              wasNpnNegotiated: false,
              npnNegotiatedProtocol: "unknown",
              wasAlternateProtocolAvailable: false,
              connectionInfo: "unknown",
            }),
          }),
        });
      }
    } else if ("chrome" in w) {
      patch(w, "chrome", { writable: true, value: undefined });
    }
  }
};
