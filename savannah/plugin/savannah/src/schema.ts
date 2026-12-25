/** What `savannah.json` means. The native reader is `savannah/src/theme.rs`; the two agree. */

export const NAV_ICON = { min: 8, max: 24, standard: 13.5, ardia: 15 };
export const TYPING_SPEED = { min: 0.1, max: 10, standard: 1 };
export const PLATFORMS = ["win64", "linux64", "macos64"] as const;
/** The sliders: least, most, standard, and how far one step goes. */
export const NUMBERS = {
  barLift: { min: 0, max: 35, standard: 0, step: 1 },
  barWidth: { min: 440, max: 960, standard: 640, step: 10 },
  addressWidth: { min: 380, max: 900, standard: 500, step: 10 },
  glassColor: { min: 0, max: 200, standard: 100, step: 5 },
  glassSolid: { min: 40, max: 100, standard: 74, step: 1 },
  terminalWidth: { min: 320, max: 900, standard: 460, step: 10 },
} as const;
export type Adjustable = keyof typeof NUMBERS;

/** What the new tab bar offers before anything is typed. */
export const START_PAGES = ["pinned", "recent", "both", "none"] as const;
export const SHARES = ["screen", "tab"] as const;
export const BROWSERS = ["chrome", "edge", "firefox", "safari"] as const;

/** The terminal's agents, by the names `savannah/terminal/Agents.swift` has for them. */
export const AGENTS = [
  ["claude", "Claude"],
  ["codex", "Codex"],
  ["opencode", "OpenCode"],
  ["agy", "Antigravity"],
] as const;
export type Agent = (typeof AGENTS)[number][0];

/** The features with nothing to set but whether they are on. All start on, but for the terminal on Windows. */
export const SWITCHES = [
  "loadingGlow",
  "compactSitePanel",
  "accentColors",
  "tintedGlass",
  "popUps",
  "popIn",
  "newTabBar",
  "longAddress",
  "terminal",
  "terminalNeverAsks",
] as const;
export type Switchable = (typeof SWITCHES)[number];

const FEATURES = {
  focusVisibility: true,
  fullscreen: true,
  keyboard: true,
  clipboardEvents: true,
  rightClick: true,
  selection: true,
  screenshare: true,
  screenshareCursor: true,
  drm: true,
  osPlatform: true,
  browserIdentity: true,
  resolutionLock: false,
  stayActive: false,
};

export type Feature = keyof typeof FEATURES;
export type Site = { host: string; subdomains: boolean };
export type SavannahSettings = Record<Switchable, boolean> & Record<Adjustable, number> & {
  navIconSize: number | null;
  startPages: (typeof START_PAGES)[number];
  /** The agents each profile has in the terminal, the one used last first. */
  terminalAgents: Record<string, Agent[]>;
  typing: { speed: number };
  spoof: {
    sites: Site[];
    features: Record<Feature, boolean>;
    platform: (typeof PLATFORMS)[number];
    browser: (typeof BROWSERS)[number];
    /** What a share is reported as. On a Mac the share window asks; elsewhere the settings do. */
    shareAs: (typeof SHARES)[number];
  };
};
export type Document = Record<string, unknown>;

const clamp = (value: number, range: { min: number; max: number }) => Math.min(range.max, Math.max(range.min, value));
const number = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const object = (value: unknown): Document =>
  value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Document) : {};
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
const flag = (value: unknown, standard = true) => (typeof value === "boolean" ? value : standard);
const oneOf = <T extends string>(value: unknown, choices: readonly T[]): T =>
  choices.includes(value as T) ? (value as T) : choices[0];

const agents = (names: unknown) =>
  list(names).filter((name): name is Agent => AGENTS.some(([agent]) => agent === name));

/** The file's text as an object; no file is an empty one, and anything broken is null. */
export function parseDocument(text: string | null): Document | null {
  if (text === null) return {};
  try {
    const doc = JSON.parse(text);
    return doc !== null && typeof doc === "object" && !Array.isArray(doc) ? doc : null;
  } catch {
    return null;
  }
}

export function readSettings(doc: Document, onWindows = false): SavannahSettings {
  const size = doc.navIconSize;
  const spoof = object(doc.spoof);
  const speed = object(doc.typing).speed;
  const features = object(spoof.features);
  return {
    ...(Object.fromEntries(SWITCHES.map((name) => [name, flag(doc[name], name !== "terminal" || !onWindows)])) as Record<Switchable, boolean>),
    ...(Object.fromEntries(
      Object.entries(NUMBERS).map(([name, range]) => [name, number(doc[name]) ? clamp(doc[name], range) : range.standard]),
    ) as Record<Adjustable, number>),
    navIconSize: size === undefined ? NAV_ICON.standard : number(size) ? clamp(size, NAV_ICON) : null,
    startPages: oneOf(doc.startPages, START_PAGES),
    terminalAgents: Object.fromEntries(
      Object.entries(object(doc.terminalAgents)).map(([profile, names]) => [profile, agents(names)]),
    ),
    typing: { speed: number(speed) && speed > 0 ? clamp(speed, TYPING_SPEED) : TYPING_SPEED.standard },
    spoof: {
      sites: list(spoof.sites).flatMap((raw) => {
        const host = siteNamed(object(raw).host);
        return host ? [{ host, subdomains: flag(object(raw).subdomains, false) }] : [];
      }),
      features: Object.fromEntries(
        Object.entries(FEATURES).map(([name, standard]) => [name, flag(features[name], standard)]),
      ) as Record<Feature, boolean>,
      platform: oneOf(spoof.platform, PLATFORMS),
      browser: oneOf(spoof.browser, BROWSERS),
      shareAs: oneOf(spoof.shareAs, SHARES),
    },
  };
}

/** A site's host as every reader has it: small letters and no dot at the end. Null for what no page's host can be. */
function siteNamed(host: unknown): string | null {
  const name = typeof host === "string" ? host.trim().toLowerCase().replace(/\.+$/, "") : "";
  return /^(?:[a-z0-9_-]+\.)*[a-z0-9_-]+$|^\[[a-f0-9:.]+\]$/.test(name) ? name : null;
}

/** The object at `key`, put there if there is none, to change in place. */
export function child(doc: Document, key: string): Document {
  const value = doc[key];
  if (value === null || typeof value !== "object" || Array.isArray(value)) doc[key] = {};
  return doc[key] as Document;
}

/** Gives a profile an agent, after those it has, or takes it away. */
export const setAgent = (profile: string, agent: Agent, on: boolean) => (doc: Document) => {
  const all = child(doc, "terminalAgents");
  const others = list(all[profile]).filter((name) => name !== agent);
  all[profile] = on ? [...others, agent] : others;
};

export const setFeature = (name: Feature, on: boolean) => (doc: Document) => {
  child(child(doc, "spoof"), "features")[name] = on;
};

/** Adds `host`, changes whether it covers its subdomains, or with null removes it. */
export const setSite = (host: string, subdomains: boolean | null) => (doc: Document) => {
  const spoof = child(doc, "spoof");
  const sites = list(spoof.sites);
  const same = (raw: unknown) => siteNamed(object(raw).host) === host;
  if (subdomains === null) spoof.sites = sites.filter((raw) => !same(raw));
  else if (sites.some(same)) spoof.sites = sites.map((raw) => (same(raw) ? { ...object(raw), subdomains } : raw));
  else spoof.sites = [...sites, { host, subdomains }];
};

/** The host of a web address, or null for anything else. */
export function hostOf(url: string): string | null {
  const [, authority = ""] = /^https?:\/\/([^/?#\\]*)/i.exec(url.trim()) ?? [];
  return siteNamed(authority.replace(/^.*@/, "").replace(/:\d*$/, ""));
}

export function spoofs(settings: SavannahSettings, url: string): boolean {
  const host = hostOf(url);
  return settings.spoof.sites.some((site) => host === site.host || (site.subdomains && !!host?.endsWith(`.${site.host}`)));
}

export function spoofChanged(before: SavannahSettings, after: SavannahSettings, url: string) {
  const on = spoofs(after, url);
  if (on !== spoofs(before, url)) return true;
  const { sites: _, shareAs: ___, ...old } = before.spoof;
  const { sites: __, shareAs: ____, ...next } = after.spoof;
  return on && JSON.stringify(old) !== JSON.stringify(next);
}

export function inheritedSite(settings: SavannahSettings, host: string) {
  return settings.spoof.sites.some((site) => site.subdomains && host.endsWith(`.${site.host}`));
}
