/** What `savannah.json` means. The native reader is `savannah/src/theme.rs`; the two agree. */

export const NAV_ICON = { min: 8, max: 24, standard: 11, ardia: 15 };
export const TYPING_SPEED = { min: 0.1, max: 10, standard: 1 };
export const PLATFORMS = ["win64", "linux64", "macos64"] as const;
export const BROWSERS = ["chrome", "edge", "firefox", "safari"] as const;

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
export type SavannahSettings = {
  navIconSize: number | null;
  loadingGlow: boolean;
  compactSitePanel: boolean;
  liquidSidebar: string[];
  typing: { speed: number };
  spoof: {
    sites: Site[];
    features: Record<Feature, boolean>;
    platform: (typeof PLATFORMS)[number];
    browser: (typeof BROWSERS)[number];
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

export function readSettings(doc: Document): SavannahSettings {
  const size = doc.navIconSize;
  const spoof = object(doc.spoof);
  const speed = object(doc.typing).speed;
  const features = object(spoof.features);
  return {
    navIconSize: size === undefined ? NAV_ICON.standard : number(size) ? clamp(size, NAV_ICON) : null,
    loadingGlow: flag(doc.loadingGlow),
    compactSitePanel: flag(doc.compactSitePanel),
    liquidSidebar: [...new Set(list(doc.liquidSidebar).filter((id): id is string => typeof id === "string"))].sort(),
    typing: { speed: number(speed) && speed > 0 ? clamp(speed, TYPING_SPEED) : TYPING_SPEED.standard },
    spoof: {
      sites: list(spoof.sites).flatMap((raw) => {
        const { host, subdomains } = object(raw);
        return typeof host === "string" && host ? [{ host: host.toLowerCase(), subdomains: flag(subdomains, false) }] : [];
      }),
      features: Object.fromEntries(
        Object.entries(FEATURES).map(([name, standard]) => [name, flag(features[name], standard)]),
      ) as Record<Feature, boolean>,
      platform: oneOf(spoof.platform, PLATFORMS),
      browser: oneOf(spoof.browser, BROWSERS),
    },
  };
}

/** The object at `key`, put there if there is none, to change in place. */
export function child(doc: Document, key: string): Document {
  const value = doc[key];
  if (value === null || typeof value !== "object" || Array.isArray(value)) doc[key] = {};
  return doc[key] as Document;
}

export const setFeature = (name: Feature, on: boolean) => (doc: Document) => {
  child(child(doc, "spoof"), "features")[name] = on;
};

export const setLiquidSidebar = (profile: string, on: boolean) => (doc: Document) => {
  const others = readSettings(doc).liquidSidebar.filter((id) => id !== profile);
  doc.liquidSidebar = on ? [...others, profile].sort() : others;
};

/** Adds `host`, changes whether it covers its subdomains, or with null removes it. */
export const setSite = (host: string, subdomains: boolean | null) => (doc: Document) => {
  const spoof = child(doc, "spoof");
  const sites = list(spoof.sites);
  const same = (raw: unknown) => String(object(raw).host).toLowerCase() === host;
  if (subdomains === null) spoof.sites = sites.filter((raw) => !same(raw));
  else if (sites.some(same)) spoof.sites = sites.map((raw) => (same(raw) ? { ...object(raw), subdomains } : raw));
  else spoof.sites = [...sites, { host, subdomains }];
};

/** The host of a web address, or null for anything else. */
export function hostOf(url: string): string | null {
  const [, authority = ""] = /^https?:\/\/([^/?#\\]*)/i.exec(url.trim()) ?? [];
  const host = authority.replace(/^.*@/, "").replace(/:\d*$/, "").replace(/\.+$/, "").toLowerCase();
  return host || null;
}

/** The host to keep for what was typed or pasted: a name or a whole address. */
export function siteTyped(text: string): string | null {
  const host = hostOf(text.includes("://") ? text : `https://${text.trim()}`);
  const name = host && /^[a-z0-9_-]+(\.[a-z0-9_-]+)*$/.test(host) && (host.includes(".") || host === "localhost");
  return name || (host && /^\[[0-9a-f:.]+\]$/.test(host)) ? host : null;
}

export function spoofs(settings: SavannahSettings, url: string): boolean {
  const host = hostOf(url);
  return settings.spoof.sites.some((site) => host === site.host || (site.subdomains && !!host?.endsWith(`.${site.host}`)));
}
