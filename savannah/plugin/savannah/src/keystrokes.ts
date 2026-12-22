/** How the clipboard becomes key presses, with Savannah's human rhythm. */

export type Key = { key: string; code: string; keyCode: number; shift: boolean; text: string };

/** Characters as a person sees them: an emoji, a flag or a letter with its accents is one. */
const CHARACTERS =
  /[\u{1F1E6}-\u{1F1FF}]{2}|.[\p{M}\u{1F3FB}-\u{1F3FF}\u{E0020}-\u{E007F}]*(?:\u200D.[\p{M}\u{1F3FB}-\u{1F3FF}]*)*/gsu;

export function charactersOf(text: string): string[] {
  const plain = text
    .replace(/\r\n|[\r\v\f\u0085\u2028\u2029]/g, "\n")
    .replace(/[\u0000-\u0008\u000E-\u001F\u007F-\u009F]/g, "");
  return plain.match(CHARACTERS) ?? [];
}

/** Milliseconds to wait after a character. */
export function delayAfter(character: string, speed: number, random: () => number = Math.random): number {
  const between = (low: number, high: number) => low + Math.floor(random() * (high - low + 1));
  const base = /^[.,!?;:]$/.test(character) ? between(90, 180) : character === " " ? between(50, 110) : between(30, 75);
  const pause = Math.floor(random() * 24) === 0 ? between(50, 120) : 0;
  return (base + pause) / speed;
}

const SYMBOLS: [string, string, number][] = [
  ["`~", "Backquote", 192],
  ["-_", "Minus", 189],
  ["=+", "Equal", 187],
  ["[{", "BracketLeft", 219],
  ["]}", "BracketRight", 221],
  ["\\|", "Backslash", 220],
  [";:", "Semicolon", 186],
  ["'\"", "Quote", 222],
  [",<", "Comma", 188],
  [".>", "Period", 190],
  ["/?", "Slash", 191],
  [" ", "Space", 32],
];

/** The key that types `character`, or null when no plain key does and it goes in as text. */
export function keyFor(character: string): Key | null {
  const key = (code: string, keyCode: number, shift: boolean) => ({ key: character, code, keyCode, shift, text: character });
  // Shift with Return is a new line everywhere; Return alone sends the message in a chat.
  if (character === "\n") return { key: "Enter", code: "Enter", keyCode: 13, shift: true, text: "\r" };
  if (/^[a-z]$/i.test(character)) {
    const upper = character.toUpperCase();
    return key(`Key${upper}`, upper.charCodeAt(0), character === upper);
  }
  if (/^\d$/.test(character)) return key(`Digit${character}`, 48 + Number(character), false);
  const digit = ")!@#$%^&*(".indexOf(character);
  if (character.length === 1 && digit >= 0) return key(`Digit${digit}`, 48 + digit, true);
  for (const [faces, code, keyCode] of SYMBOLS) {
    const face = character.length === 1 ? faces.indexOf(character) : -1;
    if (face >= 0) return key(code, keyCode, face === 1);
  }
  return null;
}

/** A held shortcut repeats; only its first press counts. */
export function firstPress(now: () => number, quiet = 600) {
  let last = -Infinity;
  return () => {
    const first = now() - last > quiet;
    last = now();
    return first;
  };
}
