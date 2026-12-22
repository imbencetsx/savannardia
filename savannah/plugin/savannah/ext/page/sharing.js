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
        ![...capture.active].some((t) => capture.tracks.get(t)?.surface === "browser")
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
  function add(track, info) {
    capture.tracks.set(track, info);
    capture.active.add(track);
    track.addEventListener("ended", () => finish(track), { once: true });
    return track;
  }
  function finish(track) {
    if (capture.active.delete(track) && !capture.active.size) capture.refresh();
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
  for (const name of ["getSettings", "getCapabilities", "getConstraints"]) {
    const read = proto[name];
    patch(proto, name, {
      writable: true,
      value: function () {
        const result = read.call(this),
          info = capture.tracks.get(this);
        if (!info) return result;
        return {
          ...result,
          displaySurface: info.surface,
          logicalSurface: true,
          cursor: name === "getCapabilities" ? ["always"] : "always",
        };
      },
    });
  }
  if (!opt.screenshare) return;
  const devices = w.MediaDevices?.prototype;
  const share = devices?.getDisplayMedia;
  if (!share) return;
  patch(devices, "getDisplayMedia", {
    writable: true,
    value: async function (options = {}) {
      if (w.location.protocol !== "https:") throw new DOMException("Tab sharing requires HTTPS.", "NotAllowedError");
      const stream = await share.call(this, { ...options, preferCurrentTab: true, selfBrowserSurface: "include" });
      if (stream.getVideoTracks()[0]?.getSettings().displaySurface === "window") {
        for (const track of stream.getTracks()) track.stop();
        throw new DOMException("Choose this tab or an entire screen.", "NotAllowedError");
      }
      const track = stream.getVideoTracks()[0];
      const surface = track.getSettings().displaySurface === "browser" ? "browser" : "monitor";
      add(track, { surface, label: surface === "browser" ? "web-contents-media-stream://100:1" : "screen:0:0" });
      capture.refresh();
      return stream;
    },
  });
};
