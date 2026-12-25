import { paths } from "ardia/fs";

const home = paths().homeDir ?? "/Users/";
export const onMac = home.startsWith("/Users/");
export const onWindows = /^[a-z]:|^\\\\/i.test(home);

/**
 * Type Clipboard's keys. On Windows, Ctrl+Win+V is the system's own (sound output), Ctrl+Alt with a letter
 * types a character on many keyboards, and Ctrl+Alt+Shift+V is already Ardia's Paste and Match Style.
 */
export const TYPE_KEYS = onWindows ? "ctrl-alt-shift-k" : "ctrl-cmd-v";
export const TYPE_KEYS_SHOWN = onMac ? "⌃⌘V" : onWindows ? "Ctrl+Alt+Shift+K" : "Ctrl+Super+V";
