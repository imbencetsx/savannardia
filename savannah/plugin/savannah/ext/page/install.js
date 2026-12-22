(() => {
  const page = globalThis.savannahPage,
    model = globalThis.savannahModel;
  delete globalThis.savannahPage;
  delete globalThis.savannahModel;
  // A matched URL embedded by an unrelated site must remain native.
  // The worker explicitly targets other origins inside listed tabs.
  if (
    !page.embedded &&
    top !== window &&
    new URL(location.ancestorOrigins[location.ancestorOrigins.length - 1]).hostname !== location.hostname
  )
    return;
  const key = "__savannahSpoof";
  const major =
    /Chrome\/(\d+)/.exec(navigator.userAgent)?.[1] ??
    window[key]?.major ??
    navigator.userAgentData?.brands.find((b) => b.brand === "Chromium")?.version;
  const base = model.options(page, window[key]?.major ?? major);
  const capture = window[key]?.capture ?? { tracks: new WeakMap(), active: new Set() };
  function refresh() {
    const opt = { ...base };
    opt.locked = !!(opt.fullscreen && (opt.resolutionLock || capture.active.size));
    const previous = window[key];
    const nativeDimension = (name) => {
      const read = Object.getOwnPropertyDescriptor(Screen.prototype, name)?.get;
      const fallback = screen[name];
      return read ? read.bind(screen) : () => fallback;
    };
    const readScreen = previous?.readScreen ?? { width: nativeDimension("width"), height: nativeDimension("height") };
    opt.resolution =
      previous?.metrics && opt.locked ? previous.display : { width: readScreen.width(), height: readScreen.height() };
    opt.pixelRatio = devicePixelRatio;
    const metrics = opt.locked
      ? (previous?.metrics ?? { ...opt.resolution, viewportWidth: innerWidth, viewportHeight: innerHeight })
      : null;
    const signature = JSON.stringify(opt);
    function install(w, traverse = true) {
      try {
        const d = w.document;
        const existing = w[key];
        if (existing?.document === d && existing.signature === signature) {
          if (!traverse) return true;
        } else {
          // Upgrade a live document cleanly. A settings change keeps an active
          // tab share running instead of ending it.
          existing?.restore({ keepPresence: opt.stayActive });
          const patches = [];
          const cleanups = new Set();
          const selectionStyles = new Map();
          function patch(object, name, descriptor) {
            if (!object) return;
            const original = Object.getOwnPropertyDescriptor(object, name);
            for (const field of ["get", "set", "value"]) {
              const fn = descriptor[field];
              if (typeof fn !== "function") continue;
              const native = original?.[field];
              const label = (field === "value" ? "" : field + " ") + name;
              try {
                Object.defineProperty(fn, "name", { value: native?.name || label, configurable: true });
                if (native) Object.defineProperty(fn, "length", { value: native.length, configurable: true });
                sources.set(fn, "function " + fn.name + "() { [native code] }");
              } catch {}
            }
            if (original && !original.configurable && original.writable && "value" in descriptor)
              descriptor.configurable = false;
            patches.push({
              object,
              name,
              original,
              descriptor: {
                configurable: true,
                ...descriptor,
                enumerable: original?.enumerable ?? false,
              },
            });
          }
          const proto = w.Document.prototype;
          const nativeHasFocus = proto.hasFocus;

          const sources = new WeakMap(),
            stringify = w.Function.prototype.toString;
          patch(w.Function.prototype, "toString", {
            writable: true,
            value: function toString() {
              return sources.get(this) ?? stringify.call(this);
            },
          });
          const run = (feature) => {
            try {
              return feature({ w, d, opt, patch, proto, cleanups, existing, refresh, capture });
            } catch {
              return null;
            }
          };
          const idlePresence = run(page.presence);
          run(page.identity);
          run(page.fullscreen);
          run(page.drm);
          run(page.sharing);
          const { typingIn, editing, editable } = run(page.selection) ?? {
            typingIn: () => null,
            editing: () => false,
            editable: () => false,
          };
          // Focus and document visibility.
          if (opt.focusVisibility) {
            for (const object of [proto, d]) {
              for (const name of ["hidden", "webkitHidden"]) patch(object, name, { get: () => false });
              for (const name of ["visibilityState", "webkitVisibilityState"])
                patch(object, name, { get: () => "visible" });
              patch(object, "hasFocus", {
                value: function hasFocus() {
                  return true;
                },
                writable: true,
              });
            }
          }
          function repair() {
            for (const p of patches) {
              try {
                Object.defineProperty(p.object, p.name, p.descriptor);
              } catch (_) {}
            }
          }

          // pageshow and pagehide go through: they mark a document arriving
          // and leaving, not the user's attention, and apps such as YouTube
          // wait for pageshow before they render anything. They still
          // repair the patches (lifecycleTypes, below).
          const visibilityTypes = new Set(["visibilitychange", "webkitvisibilitychange", "freeze", "resume"]);
          const lifecycleTypes = new Set(["pagehide", "pageshow"]);
          const focusTypes = new Set(["focus", "blur", "focusin", "focusout"]);
          const boundaryTypes = new Set([
            "mouseenter",
            "mouseleave",
            "mouseover",
            "mouseout",
            "pointerenter",
            "pointerleave",
            "pointerover",
            "pointerout",
          ]);
          const leaveTypes = new Set([
            "mouseleave",
            "mouseout",
            "pointerleave",
            "pointerout",
            "pointercancel",
            "lostpointercapture",
            "touchcancel",
          ]);
          const fullscreenTypes = new Set([
            "fullscreenchange",
            "webkitfullscreenchange",
            "fullscreenerror",
            "webkitfullscreenerror",
          ]);
          const selectionTypes = new Set(["selectionchange", "selectstart", "select"]);
          const keyTypes = new Set(["keydown", "keyup", "keypress"]);
          const clipboardTypes = new Set(["copy", "cut", "paste", "beforecopy", "beforecut", "beforepaste"]);
          // Listener wrappers cover every type that any setting can filter, so
          // changing settings later still applies to listeners added earlier.
          const filtered = new Set([
            ...visibilityTypes,
            ...lifecycleTypes,
            ...focusTypes,
            ...boundaryTypes,
            ...leaveTypes,
            ...fullscreenTypes,
            ...selectionTypes,
            ...keyTypes,
            ...clipboardTypes,
            "contextmenu",
            "resize",
          ]);

          // Keys pressed on the page reach it, as they would anywhere: letters,
          // Space, the arrows, Enter, Escape and the like, so a video player's
          // own keys (YouTube's C, K, J, L, ← →) and a game's work. A shortcut
          // held with ⌘, ⌃ or ⌥ (Option as AltGraph still types), a modifier on
          // its own and the function keys stay hidden: they tell the page what
          // you do around it, like copying or switching away.
          const pageKeys = new Set([
            "ArrowLeft",
            "ArrowRight",
            "ArrowUp",
            "ArrowDown",
            "Enter",
            "Escape",
            "Tab",
            "Backspace",
            "Delete",
            "Home",
            "End",
            "PageUp",
            "PageDown",
          ]);
          const pageKey = (event) => {
            const altGraph = !!event.getModifierState?.("AltGraph");
            if ((event.ctrlKey && !altGraph) || event.metaKey || (event.altKey && !altGraph) || !event.key)
              return false;
            return event.key.length === 1 || pageKeys.has(event.key);
          };

          const decisions = new WeakMap();
          const awayTargets = new WeakSet();
          function decide(event) {
            const type = event.type,
              trusted = event.isTrusted;
            if (opt.focusVisibility) {
              if (visibilityTypes.has(type)) return true;
              if (focusTypes.has(type)) {
                const target = event.target;
                if (target === w || target === d) return true;
                // Moving focus between inputs still works. Focus lost or regained
                // only because the browser window changed stays hidden.
                if ((type === "blur" || type === "focusout") && trusted && !nativeHasFocus.call(d)) {
                  if (target) awayTargets.add(target);
                  return true;
                }
                if ((type === "focus" || type === "focusin") && target && awayTargets.has(target)) {
                  if (type === "focusin") awayTargets.delete(target);
                  return true;
                }
                return false;
              }
              // The pointer leaving the page is never reported.
              if (trusted && leaveTypes.has(type) && (!boundaryTypes.has(type) || !event.relatedTarget)) return true;
            }
            if (opt.fullscreen && fullscreenTypes.has(type)) return true;
            if (!trusted) return false;
            if (opt.selection && boundaryTypes.has(type)) return true;
            // Selection events where you type reach the page: an editor follows
            // its caret by them.
            if (opt.selection && selectionTypes.has(type)) {
              let selection = null;
              try {
                selection = w.getSelection();
              } catch (_) {}
              return !(
                typingIn() ||
                (selection && editing(selection)) ||
                (type === "selectstart" && editable(event.target))
              );
            }
            if (opt.fullscreen && opt.locked && type === "resize") return true;
            if (opt.keyboard && keyTypes.has(type)) return !pageKey(event);
            if (opt.clipboardEvents && clipboardTypes.has(type)) return true;
            return opt.rightClick && type === "contextmenu";
          }
          function blocks(event) {
            if (!event || !filtered.has(event.type)) return false;
            let decision = decisions.get(event);
            if (decision === undefined) {
              decision = decide(event);
              decisions.set(event, decision);
            }
            return decision;
          }
          // Script-dispatched events reach listeners unless they disclose
          // document visibility, window focus or fullscreen changes.
          function blocksDispatch(target, event) {
            const type = event?.type;
            if (
              opt.focusVisibility &&
              (visibilityTypes.has(type) || (focusTypes.has(type) && (target === w || target === d)))
            )
              return true;
            return opt.fullscreen && fullscreenTypes.has(type);
          }
          const neutralize = (event) => {
            try {
              Object.defineProperty(event, "preventDefault", { configurable: true, value() {} });
              Object.defineProperty(event, "returnValue", { configurable: true, get: () => true, set() {} });
            } catch (_) {}
          };
          function suppress(event) {
            // Repair after lifecycle transitions, including back/forward-cache restoration.
            if (visibilityTypes.has(event.type) || lifecycleTypes.has(event.type)) repair();
            // The page cannot prevent the native context menu.
            if (opt.rightClick && event.type === "contextmenu" && event.isTrusted) neutralize(event);
            if (blocks(event)) {
              event.stopImmediatePropagation();
              event.stopPropagation();
            }
          }
          // Restore text selection and input focus on the clicked branch only:
          // user-select:none is relaxed and mouse-down cancellation is ignored.
          function allowSelection(event) {
            if (!event.isTrusted || event.button !== 0) return;
            let element = event.composedPath?.()[0] || event.target;
            if (element?.nodeType === 3) element = element.parentElement;
            while (element?.style && element.ownerDocument === d) {
              const computed = w.getComputedStyle?.(element);
              if (computed?.userSelect === "none" || computed?.webkitUserSelect === "none") {
                let properties = selectionStyles.get(element);
                if (!properties) {
                  properties = new Map();
                  selectionStyles.set(element, properties);
                }
                for (const property of ["user-select", "-webkit-user-select"]) {
                  if (!properties.has(property))
                    properties.set(property, {
                      value: element.style.getPropertyValue(property),
                      priority: element.style.getPropertyPriority(property),
                    });
                  element.style.setProperty(property, "text", "important");
                }
              }
              element = element.parentElement || element.getRootNode?.().host;
            }
            neutralize(event);
          }

          const eventProto = w.EventTarget.prototype;
          const nativeAdd = w.__savannahNativeAdd ?? eventProto.addEventListener;
          Object.defineProperty(w, "__savannahNativeAdd", {
            value: nativeAdd,
            configurable: true,
          });
          const nativeRemove = w.__savannahNativeRemove ?? eventProto.removeEventListener;
          Object.defineProperty(w, "__savannahNativeRemove", {
            value: nativeRemove,
            configurable: true,
          });
          const nativeDispatch = eventProto.dispatchEvent;
          // Wrapper identity survives toggles so removeEventListener and once/AbortSignal
          // retain their native behavior. Off mode forwards to the original callback.
          const wrappers = w.__savannahListenerWrappers ?? new WeakMap();
          Object.defineProperty(w, "__savannahListenerWrappers", {
            value: wrappers,
            configurable: true,
          });
          function wrapped(listener) {
            if (!listener || (typeof listener !== "function" && typeof listener !== "object")) return listener;
            let result = wrappers.get(listener);
            if (!result) {
              result = function (event) {
                if (w[key]?.blocks?.(event)) return;
                if (typeof listener === "function") return listener.call(this, event);
                return listener.handleEvent?.(event);
              };
              wrappers.set(listener, result);
            }
            return result;
          }
          patch(eventProto, "addEventListener", {
            writable: true,
            value: function (type, listener, options) {
              return nativeAdd.call(this, type, filtered.has(String(type)) ? wrapped(listener) : listener, options);
            },
          });
          patch(eventProto, "removeEventListener", {
            writable: true,
            value: function (type, listener, options) {
              nativeRemove.call(this, type, listener, options);
              const wrapper = listener && wrappers.get(listener);
              if (wrapper) nativeRemove.call(this, type, wrapper, options);
            },
          });
          patch(eventProto, "dispatchEvent", {
            writable: true,
            value: function (event) {
              if (blocksDispatch(this, event)) return true;
              return nativeDispatch.call(this, event);
            },
          });
          const handlers = [];
          const handlerRecords = new WeakMap();
          const originals = new WeakMap();
          // onfocus/onkeydown/oncopy handlers do not go through addEventListener.
          // VisualViewport's onresize/onscroll too: a page that watches the
          // viewport there would see the window change size.
          for (const object of [
            w,
            w.Document.prototype,
            w.HTMLElement.prototype,
            w.SVGElement?.prototype,
            w.VisualViewport?.prototype,
          ]) {
            if (!object) continue;
            for (const type of filtered) {
              const name = "on" + type;
              const descriptor = Object.getOwnPropertyDescriptor(object, name);
              if (!descriptor?.set || !descriptor?.get || !descriptor.configurable) continue;
              patch(object, name, {
                get: function () {
                  const value = descriptor.get.call(this);
                  return originals.get(value) ?? value;
                },
                set: function (listener) {
                  const wrapper = typeof listener === "function" ? wrapped(listener) : listener;
                  if (typeof wrapper === "function") originals.set(wrapper, listener);
                  let records = handlerRecords.get(this);
                  if (!records) {
                    records = new Map();
                    handlerRecords.set(this, records);
                    handlers.push(new WeakRef(this));
                  }
                  records.set(name, { descriptor, wrapper, listener });
                  descriptor.set.call(this, wrapper);
                },
              });
            }
          }
          // A parent can inspect a newly created about:blank frame synchronously,
          // before its load event or a MutationObserver callback.
          for (const frameProto of [w.HTMLIFrameElement.prototype, w.HTMLFrameElement?.prototype]) {
            if (!frameProto) continue;
            for (const name of ["contentWindow", "contentDocument"]) {
              const descriptor = Object.getOwnPropertyDescriptor(frameProto, name);
              if (!descriptor?.get || !descriptor.configurable) continue;
              patch(frameProto, name, {
                get: function () {
                  const value = descriptor.get.call(this);
                  try {
                    install(name === "contentWindow" ? value : value?.defaultView, false);
                  } catch (_) {}
                  return value;
                },
              });
            }
          }
          const listeners = [...filtered].map((type) => [type, suppress]);
          if (opt.selection) listeners.push(["pointerdown", allowSelection], ["mousedown", allowSelection]);
          for (const [type, listener] of listeners) nativeAdd.call(w, type, listener, true);
          const state = {
            signature,
            document: d,
            repair,
            blocks,
            stayActive: opt.stayActive,
            idlePresence,
            major: previous?.major ?? major,
            display: opt.resolution,
            capture,
            metrics,
            readScreen,
            restore({ keepPresence = false } = {}) {
              if (!keepPresence) idlePresence?.stop();
              for (const cleanup of [...cleanups]) cleanup();
              for (const [type, listener] of listeners) nativeRemove.call(w, type, listener, true);
              for (const reference of handlers) {
                const target = reference.deref();
                if (!target) continue;
                for (const h of handlerRecords.get(target).values()) {
                  if (h.descriptor.get.call(target) === h.wrapper) h.descriptor.set.call(target, h.listener);
                }
              }
              for (const [element, properties] of selectionStyles) {
                for (const [property, original] of properties) {
                  if (
                    element.style.getPropertyValue(property) !== "text" ||
                    element.style.getPropertyPriority(property) !== "important"
                  )
                    continue;
                  if (original.value) element.style.setProperty(property, original.value, original.priority);
                  else element.style.removeProperty(property);
                }
              }
              selectionStyles.clear();
              for (const p of [...patches].reverse()) {
                try {
                  // Keep callback identity stable across toggles so re-adding a listener
                  // while off cannot register its original alongside its wrapper.
                  if (p.object === eventProto && (p.name === "addEventListener" || p.name === "removeEventListener"))
                    continue;
                  if (p.original) Object.defineProperty(p.object, p.name, p.original);
                  else delete p.object[p.name];
                } catch (_) {}
              }
              delete w[key];
            },
          };
          Object.defineProperty(w, key, { configurable: true, value: state });
          repair();
        }
        // An inaccessible frame must not prevent subsequent frames from being processed.
        if (traverse) {
          for (let i = 0; i < w.frames.length; i++) {
            try {
              install(w.frames[i]);
            } catch (_) {}
          }
        }
        return true;
      } catch (_) {
        return false;
      }
    }
    install(window);
    if (window === top && previous && !!previous.metrics !== opt.locked)
      window.dispatchEvent(new Event("savannah-layout"));
  }
  refresh();
})();
