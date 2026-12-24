globalThis.savannahPage.sharing = ({ w, d, opt, patch, capture, refresh, cleanups }) => {
  if (w !== w.top) {
    if (opt.screenshare && w.MediaDevices)
      patch(w.MediaDevices.prototype, "getDisplayMedia", {
        writable: true,
        value: async function () {
          throw new DOMException("Tab sharing requires an HTTPS top-level page.", "NotAllowedError");
        },
      });
    return;
  }
  capture.refresh = refresh;
  if (!opt.screenshare && !capture.active.size) return;
  // The native picker owns the stream. For tab capture the compositor also
  // captures a parked pointer drawn on the shared page while the mouse is out.
  if (opt.screenshareCursor) {
    const pointer = d.createElement("canvas");
    pointer.width = 18;
    pointer.height = 24;
    pointer.style.cssText =
      "position:fixed!important;z-index:2147483647!important;pointer-events:none!important;width:18px!important;height:24px!important";
    const hide = () => pointer.remove();
    const park = (event) => {
      if (
        !event.isTrusted ||
        event.relatedTarget ||
        ![...capture.active].some((t) => capture.tracks.get(t)?.ownTab)
      )
        return;
      const clamp = (x, max) => Math.max(38, Math.min(x, max - 38)) + "px";
      pointer.style.left = clamp(event.clientX, w.innerWidth);
      pointer.style.top = clamp(event.clientY, w.innerHeight);
      const ctx = pointer.getContext("2d");
      const path = new Path2D("M2 2L2 19L6 15L10 23L14 21L10 13L16 13Z");
      ctx.strokeStyle = "white";
      ctx.lineWidth = 2;
      ctx.stroke(path);
      ctx.fill(path);
      (d.fullscreenElement || d.documentElement).append(pointer);
    };
    const add = w.__savannahNativeAdd ?? w.addEventListener;
    const remove = w.__savannahNativeRemove ?? w.removeEventListener;
    add.call(w, "pointerout", park, true);
    add.call(w, "pointermove", hide, true);
    cleanups.add(() => {
      remove.call(w, "pointerout", park, true);
      remove.call(w, "pointermove", hide, true);
      hide();
    });
  }
  const proto = w.MediaStreamTrack.prototype;
  const stop = proto.stop,
    clone = proto.clone,
    cloneStream = w.MediaStream.prototype.clone;
  const label = Object.getOwnPropertyDescriptor(proto, "label");
  const crop = w.BrowserCaptureMediaStreamTrack?.prototype.cropTo;
  function add(track, info) {
    capture.tracks.set(track, info);
    capture.active.add(track);
    track.addEventListener("ended", () => finish(track), { once: true });
    return track;
  }
  function finish(track) {
    if (!capture.active.delete(track) || capture.active.size) return;
    capture.unframe?.();
    capture.refresh();
  }
  patch(proto, "stop", {
    writable: true,
    value: function () {
      stop.call(this);
      finish(this);
    },
  });
  patch(proto, "clone", {
    writable: true,
    value: function () {
      const track = clone.call(this),
        info = capture.tracks.get(this);
      return info ? add(track, info) : track;
    },
  });
  patch(w.MediaStream.prototype, "clone", {
    writable: true,
    value: function () {
      const tracks = this.getTracks();
      return tracks.some((t) => capture.tracks.has(t))
        ? new w.MediaStream(tracks.map((t) => t.clone()))
        : cloneStream.call(this);
    },
  });
  patch(proto, "label", {
    get: function () {
      return capture.tracks.get(this)?.label ?? label.get.call(this);
    },
  });
  for (const name of ["getSettings", "getCapabilities"]) {
    const read = proto[name];
    patch(proto, name, {
      writable: true,
      value: function () {
        const result = read.call(this),
          info = capture.tracks.get(this);
        if (!info) return result;
        const { surface, deviceId } = info;
        return { ...result, deviceId, ...("displaySurface" in result && { displaySurface: surface }) };
      },
    });
  }
  // Which tab is shared shows in what the capture was asked for.
  const constraints = proto.getConstraints;
  patch(proto, "getConstraints", {
    writable: true,
    value: function () {
      const asked = constraints.call(this);
      if (capture.tracks.has(this)) delete asked.deviceId;
      return asked;
    },
  });
  if (!opt.screenshare) return;
  // Held at the display's size, the page is drawn smaller, in a corner of what
  // is captured. Cropped to it, viewers see it whole.
  async function frame(track) {
    const settled = (ms) => new Promise((done) => w.setTimeout(done, ms));
    const marker = d.createElement("div");
    marker.style.cssText = "position:fixed!important;inset:0!important;z-index:-1!important;pointer-events:none!important";
    const keep = () => marker.isConnected || d.documentElement?.append(marker);
    const watch = new w.MutationObserver(keep);
    const unframe = () => {
      watch.disconnect();
      marker.remove();
    };
    keep();
    await settled(250); // for the page to take its size
    try {
      await crop.call(track, await w.CropTarget.fromElement(marker));
    } catch {
      return unframe();
    }
    watch.observe(d.documentElement, { childList: true });
    capture.unframe = unframe;
    if (!capture.active.size) return unframe();
    // A page at rest sends no frame: a change nobody can see brings the cropped one.
    marker.style.background = "rgb(0 0 0 / 1%)";
    await settled(100);
    marker.style.background = "";
  }
  // Says of a track what the share window was told to say. `report` and
  // `itself` come from there (`savannah/src/ui/share.rs`), but not on Linux or Windows:
  // the window is Chromium's own there, and Spoof Mode's settings say it.
  function disguise(track, ownTab) {
    const surface = capture.report ?? (opt.shareAsTab ? "browser" : "monitor");
    const asTab = surface === "browser";
    const source = asTab ? "web-contents-media-stream://100:1" : "screen:0:0";
    if (track.kind === "audio") {
      add(track, { deviceId: asTab ? source : "loopback", label: asTab ? "Tab audio" : "System Audio" });
      return;
    }
    // A tab's track has a class of its own, with cropTo and restrictTo.
    const own = (asTab && w.BrowserCaptureMediaStreamTrack) || w.MediaStreamTrack;
    Object.setPrototypeOf(track, own.prototype);
    add(track, { ownTab, surface, deviceId: source, label: source });
  }
  const devices = w.MediaDevices?.prototype;
  const share = devices?.getDisplayMedia;
  if (!share) return;
  // Whether the tab shared is this one: it then has the mark this page was just given.
  const chromiumPicker = opt.onLinux || opt.onWindows;
  async function sharesItself(track, mark) {
    if (!chromiumPicker) return capture.itself;
    for (let tries = 0; tries < 5; tries++) {
      const handle = track?.getCaptureHandle?.()?.handle;
      if (handle) return handle === mark;
      await new Promise((done) => w.setTimeout(done, 20));
    }
    return false;
  }
  patch(devices, "getDisplayMedia", {
    writable: true,
    value: async function (options = {}) {
      if (!w.isSecureContext) throw new DOMException("Sharing requires HTTPS.", "NotAllowedError");
      const mark = String(Math.random());
      const marked = chromiumPicker;
      if (marked) this.setCaptureHandleConfig?.({ handle: mark, permittedOrigins: [w.location.origin] });
      let stream, ownTab;
      try {
        // Chromium's own window offers nothing but this tab where that is preferred.
        stream = await share.call(this, { ...options, preferCurrentTab: !chromiumPicker, selfBrowserSurface: "include" });
        const [picture] = stream.getVideoTracks();
        ownTab = picture?.getSettings().displaySurface === "browser" && (await sharesItself(picture, mark));
      } finally {
        if (marked) this.setCaptureHandleConfig?.({});
      }
      const [picture] = stream.getVideoTracks();
      for (const track of stream.getTracks()) disguise(track, ownTab);
      capture.refresh();
      if (ownTab && crop) await frame(picture);
      return stream;
    },
  });
};
