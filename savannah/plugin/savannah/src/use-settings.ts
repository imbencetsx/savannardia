import type { ViewContext } from "ardia/ui";
import { changed as themeChanged } from "ardia/theme";
import { openSettings } from "./settings.ts";

/** The settings, with the view drawn again whenever they or the theme change. */
export function useSettings(cx: ViewContext<{}>) {
  const settings = openSettings();
  const wired = cx.useRef(false);
  if (!wired.current) {
    wired.current = true;
    settings.onChange(() => cx.notify());
    themeChanged.on(() => cx.notify());
  }
  return settings;
}
