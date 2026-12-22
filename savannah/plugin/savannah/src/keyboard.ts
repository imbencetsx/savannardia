import type { KeyPayload } from "ardia/ui";

// Ardia focuses a whole view and sends each key to every handler in it.
export function keyboard(index: number, select: (next: number) => void) {
  const handlers: ((key: string) => void)[] = [];
  return {
    bind(disabled: boolean | undefined, handle: (key: string) => void) {
      if (disabled) return "";
      const at = handlers.push(handle) - 1;
      return at === index ? "border-[1px] border-[#0a84ff]" : "";
    },
    clear: () => select(-1),
    onKeyDown({ key, modifiers, held }: KeyPayload) {
      if (modifiers.platform || modifiers.control || modifiers.alt || !handlers.length) return;
      if (key === "tab") {
        const last = handlers.length - 1;
        select(modifiers.shift ? (index <= 0 ? last : index - 1) : index >= last ? 0 : index + 1);
      } else if (key === "escape") select(-1);
      else if (!held || key === "left" || key === "right") handlers[index]?.(key);
    },
  };
}
