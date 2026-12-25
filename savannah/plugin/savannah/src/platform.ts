import { paths } from "ardia/fs";

const home = paths().homeDir ?? "/Users/";
export const onMac = home.startsWith("/Users/");
export const onWindows = /^[a-z]:|^\\\\/i.test(home);

/**
 * Type Clipboard's keys. On Windows, Ctrl+Win+V is the system's own (sound output), and Ctrl+Alt with
 * a letter types a character on many keyboards. Shift with 9 comes as what it types there, "(" on some and ")" on
 * others, and as itself while a page has the keyboard.
 */
export const TYPE_KEYS = onWindows ? ["ctrl-shift-9", "ctrl-shift-(", "ctrl-shift-)", "ctrl-(", "ctrl-)"] : ["ctrl-cmd-v"];
/** The same as a page sees it in a keydown, held as a condition on `event`. */
export const TYPE_KEYS_IN_PAGE = onWindows
  ? 'event.ctrlKey && event.shiftKey && event.code === "Digit9"'
  : 'event.ctrlKey && event.metaKey && event.code === "KeyV"';
export const TYPE_KEYS_SHOWN = onMac ? "⌃⌘V" : onWindows ? "Ctrl+Shift+9" : "Ctrl+Super+V";
