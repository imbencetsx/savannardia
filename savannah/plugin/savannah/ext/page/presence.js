globalThis.savannahPage.presence = ({ w, d, opt, patch, cleanups, existing }) => {
  function makeIdlePresence(w) {
    let enabled = true;
    const soon = w.setTimeout.bind(w);
    class IdleDetector extends w.EventTarget {
      #started = false;
      #signal;
      onchange = null;

      constructor() {
        super();
        this.addEventListener("change", (event) => {
          if (typeof this.onchange === "function") this.onchange(event);
        });
      }

      static async requestPermission() {
        return enabled ? "granted" : "denied";
      }
      get userState() {
        return enabled && this.#started && !this.#signal?.aborted ? "active" : null;
      }
      get screenState() {
        return this.userState === "active" ? "unlocked" : null;
      }

      async start({ threshold = 60000, signal } = {}) {
        if (!enabled) throw new w.DOMException("Stay active is off.", "NotAllowedError");
        if (this.userState !== null) throw new w.DOMException("The detector is already started.", "InvalidStateError");
        if (threshold < 60000) throw new w.TypeError("The minimum threshold is 60000 ms.");
        if (signal?.aborted) throw signal.reason;
        this.#signal = signal;
        this.#started = true;
        soon(() => {
          if (this.#signal === signal && this.userState !== null) this.dispatchEvent(new w.Event("change"));
        }, 0);
      }
    }

    class IdlePermissionStatus extends w.EventTarget {
      name = "idle-detection";
      onchange = null;
      get state() {
        return enabled ? "granted" : "denied";
      }
    }
    return {
      IdleDetector,
      permission: new IdlePermissionStatus(),
      stop() {
        enabled = false;
      },
    };
  }
  const idlePresence =
    opt.stayActive && w === w.top && w.isSecureContext && opt.idleDetectionHosts.includes(w.location.hostname)
      ? (existing?.idlePresence ?? makeIdlePresence(w))
      : null;
  if (idlePresence) {
    patch(w, "IdleDetector", { value: idlePresence.IdleDetector, writable: true });
    const permissions = w.Permissions?.prototype;
    const query = permissions?.query;
    if (query)
      patch(permissions, "query", {
        writable: true,
        value: function (descriptor) {
          if (descriptor?.name === "idle-detection") return w.Promise.resolve(idlePresence.permission);
          return query.call(this, descriptor);
        },
      });
  }
  if (opt.stayActive && w === w.top) {
    const clearTimer = w.clearInterval.bind(w);
    let active = true;
    const nudge = () => {
      if (!active) return;
      try {
        const x = Math.round(w.innerWidth / 2 + Math.random() * 16 - 8);
        const y = Math.round(w.innerHeight / 2 + Math.random() * 16 - 8);
        const target = d.elementFromPoint(x, y) || d.body || d.documentElement;
        const init = {
          bubbles: true,
          cancelable: true,
          composed: true,
          clientX: x,
          clientY: y,
          screenX: x,
          screenY: y,
          view: w,
        };
        if (w.PointerEvent)
          target.dispatchEvent(new w.PointerEvent("pointermove", { ...init, pointerType: "mouse", isPrimary: true }));
        target.dispatchEvent(new w.MouseEvent("mousemove", init));
      } catch (_) {}
    };
    const timer = w.setInterval(nudge, opt.nudgeEvery || 45000);
    cleanups.add(() => {
      active = false;
      try {
        clearTimer(timer);
      } catch (_) {}
    });
  }
  return idlePresence;
};
