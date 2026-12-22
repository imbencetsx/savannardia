globalThis.savannahPage.fullscreen = ({ w, d, opt, patch, proto }) => {
  // Fullscreen lock: the page always sees a full-screen document on a
  // display of the locked resolution, and never sees exit or re-entry.
  if (opt.fullscreen) {
    let fullscreenElement = null;
    const element = () => (fullscreenElement?.isConnected ? fullscreenElement : d.documentElement);
    for (const object of [proto, d]) {
      for (const name of ["fullscreenElement", "webkitFullscreenElement", "webkitCurrentFullScreenElement"])
        patch(object, name, { get: element });
      for (const name of ["fullscreenEnabled", "webkitFullscreenEnabled", "webkitIsFullScreen", "webkitFullScreen"])
        patch(object, name, { get: () => true });
      if ("fullscreen" in proto) patch(object, "fullscreen", { get: () => true });
    }
    const settle = (result) =>
      result && typeof result.catch === "function" ? result.catch(() => {}) : w.Promise.resolve();
    const nativeExit = proto.exitFullscreen;
    patch(proto, "exitFullscreen", {
      writable: true,
      value: function exitFullscreen() {
        try {
          return settle(nativeExit?.call(this));
        } catch (_) {
          return w.Promise.resolve();
        }
      },
    });
    for (const name of ["webkitExitFullscreen", "webkitCancelFullScreen"]) {
      const native = proto[name];
      patch(proto, name, {
        writable: true,
        value: function () {
          try {
            native?.call(this);
          } catch (_) {}
        },
      });
    }
    // Requests enter real fullscreen, as in a normal browser.
    const nativeRequest = w.Element.prototype.requestFullscreen;
    patch(w.Element.prototype, "requestFullscreen", {
      writable: true,
      value: function requestFullscreen(...args) {
        fullscreenElement = this;
        try {
          return settle(nativeRequest?.apply(this, args));
        } catch (_) {
          return w.Promise.resolve();
        }
      },
    });
    for (const name of ["webkitRequestFullscreen", "webkitRequestFullScreen"]) {
      const native = w.Element.prototype[name];
      patch(w.Element.prototype, name, {
        writable: true,
        value: function (...args) {
          fullscreenElement = this;
          try {
            native?.apply(this, args);
          } catch (_) {}
        },
      });
    }
    const width = () => (opt.locked ? opt.resolution.width : w.innerWidth);
    const height = () => (opt.locked ? opt.resolution.height : w.innerHeight);
    if (opt.locked && opt.pixelRatio > 0) patch(w, "devicePixelRatio", { get: () => opt.pixelRatio });
    if (opt.locked) {
      for (const [name, value] of Object.entries({ innerWidth: width, innerHeight: height }))
        patch(w, name, { get: value });
      const viewportProto = w.VisualViewport?.prototype;
      if (viewportProto) {
        for (const [name, value] of Object.entries({ width, height, scale: () => 1 })) {
          if (Object.getOwnPropertyDescriptor(viewportProto, name)?.get) patch(viewportProto, name, { get: value });
        }
      }
      const root = (element) => element === d.documentElement || (element === d.body && d.compatMode === "BackCompat");
      for (const [name, value] of [
        ["clientWidth", width],
        ["clientHeight", height],
      ]) {
        const original = Object.getOwnPropertyDescriptor(w.Element.prototype, name);
        if (original?.get)
          patch(w.Element.prototype, name, {
            get: function () {
              return root(this) ? value() : original.get.call(this);
            },
          });
      }
      // The root's and the body's own size changes are not reported.
      const NativeResizeObserver = w.ResizeObserver;
      if (NativeResizeObserver) {
        const LockedResizeObserver = function ResizeObserver(callback) {
          if (!new.target) throw new w.TypeError("Constructor ResizeObserver requires 'new'");
          const seen = new WeakMap();
          return Reflect.construct(
            NativeResizeObserver,
            [
              function (entries, observer) {
                const kept = entries.filter((entry) => {
                  if (entry.target !== d.documentElement && entry.target !== d.body) return true;
                  const first = !seen.has(entry.target);
                  seen.set(entry.target, true);
                  return first;
                });
                if (kept.length) return callback.call(this, kept, observer);
              },
            ],
            new.target,
          );
        };
        LockedResizeObserver.prototype = NativeResizeObserver.prototype;
        Object.defineProperty(LockedResizeObserver, "toString", { value: () => NativeResizeObserver.toString() });
        patch(w, "ResizeObserver", { writable: true, value: LockedResizeObserver });
      }
    }
    for (const object of [w.Screen.prototype, w.screen]) {
      for (const [name, value] of Object.entries({
        width,
        height,
        availWidth: width,
        availHeight: height,
        availLeft: () => 0,
        availTop: () => 0,
        left: () => 0,
        top: () => 0,
        colorDepth: () => 24,
        pixelDepth: () => 24,
        isExtended: () => false,
      })) {
        if (name in w.screen || ["width", "height", "isExtended"].includes(name)) patch(object, name, { get: value });
      }
    }
    const orientation = w.ScreenOrientation?.prototype;
    if (orientation) {
      patch(orientation, "type", { get: () => "landscape-primary" });
      patch(orientation, "angle", { get: () => 0 });
    }
    for (const [name, value] of Object.entries({
      outerWidth: width,
      outerHeight: height,
      screenX: () => 0,
      screenY: () => 0,
      screenLeft: () => 0,
      screenTop: () => 0,
      fullScreen: () => true,
    }))
      patch(w, name, { get: value });
    const mediaProto = w.MediaQueryList?.prototype;
    const nativeMatches = mediaProto && Object.getOwnPropertyDescriptor(mediaProto, "matches")?.get;
    const nativeMatchMedia = w.matchMedia;
    if (nativeMatches && nativeMatchMedia) {
      patch(mediaProto, "matches", {
        get: function () {
          const query = this.media.replace(/\(\s*display-mode\s*:\s*([a-z-]+)\s*\)/gi, (_, mode) =>
            mode.toLowerCase() === "fullscreen" ? "(min-width: 0px)" : "(max-width: -1px)",
          );
          return query === this.media ? nativeMatches.call(this) : nativeMatches.call(nativeMatchMedia.call(w, query));
        },
      });
    }
  }
};
