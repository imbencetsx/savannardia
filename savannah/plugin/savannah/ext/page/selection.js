globalThis.savannahPage.selection = ({ w, d, opt, patch, proto }) => {
  const nativeAnchor = Object.getOwnPropertyDescriptor(w.Selection?.prototype ?? {}, "anchorNode")?.get;
  const nativeFocus = Object.getOwnPropertyDescriptor(w.Selection?.prototype ?? {}, "focusNode")?.get;
  const nativeActive = Object.getOwnPropertyDescriptor(proto, "activeElement")?.get;
  const editable = (node) => {
    if (!node) return false;
    if (d.designMode === "on") return true;
    const element = node.nodeType === 1 ? node : node.parentElement;
    return !!element?.isContentEditable;
  };
  const textBox = (element) =>
    (w.HTMLInputElement && element instanceof w.HTMLInputElement) ||
    (w.HTMLTextAreaElement && element instanceof w.HTMLTextAreaElement);
  // The element typed into now, through shadow roots.
  const typingIn = () => {
    let element = nativeActive ? nativeActive.call(d) : d.activeElement;
    while (element?.shadowRoot?.activeElement) element = element.shadowRoot.activeElement;
    return element && (textBox(element) || element.isContentEditable || d.designMode === "on") ? element : null;
  };
  const editing = (selection) => {
    try {
      const anchor = nativeAnchor?.call(selection),
        focus = nativeFocus?.call(selection);
      return !!anchor && editable(anchor) && editable(focus);
    } catch (_) {
      return false;
    }
  };
  if (opt.selection) {
    let nativeSelection = null;
    try {
      nativeSelection = w.getSelection?.();
    } catch (_) {}
    const selectionProto = w.Selection?.prototype;
    const hidden = (selection) => selection === nativeSelection && !editing(selection);
    if (nativeSelection && selectionProto) {
      for (const [name, value] of Object.entries({
        anchorNode: null,
        anchorOffset: 0,
        focusNode: null,
        focusOffset: 0,
        baseNode: null,
        baseOffset: 0,
        extentNode: null,
        extentOffset: 0,
        isCollapsed: true,
        rangeCount: 0,
        type: "None",
        direction: "none",
      })) {
        const original = Object.getOwnPropertyDescriptor(selectionProto, name);
        if (original?.get)
          patch(selectionProto, name, {
            get: function () {
              return hidden(this) ? value : original.get.call(this);
            },
          });
      }
      for (const [name, replacement] of Object.entries({
        toString: () => "",
        containsNode: () => false,
        getComposedRanges: () => [],
        getRangeAt: () => {
          throw new w.DOMException("The selection has no ranges.", "IndexSizeError");
        },
      })) {
        const original = Object.getOwnPropertyDescriptor(selectionProto, name);
        if (typeof original?.value === "function")
          patch(selectionProto, name, {
            writable: true,
            value: function (...args) {
              return hidden(this) ? replacement() : original.value.apply(this, args);
            },
          });
      }
    }
    // A text box shows its caret while it is typed in; one that isn't
    // focused says nothing of what was selected in it.
    for (const constructor of [w.HTMLInputElement, w.HTMLTextAreaElement]) {
      if (!constructor?.prototype) continue;
      for (const name of ["selectionStart", "selectionEnd", "selectionDirection"]) {
        const original = Object.getOwnPropertyDescriptor(constructor.prototype, name);
        if (original?.get)
          patch(constructor.prototype, name, {
            set: original.set,
            get: function () {
              const value = original.get.call(this);
              if (this.ownerDocument !== d || value === null || typingIn() === this) return value;
              return name === "selectionDirection" ? "none" : 0;
            },
          });
      }
    }
  }

  return { typingIn, editing, editable };
};
