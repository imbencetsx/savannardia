import { openSettings } from "./settings.ts";

/**
 * Each feature starts by itself, so one that fails leaves the rest running.
 * Ardia ends timers, listeners and DevTools sessions itself when it stops a plugin.
 */
async function start(name: string, run: () => Promise<unknown>) {
  try {
    await run();
  } catch (error) {
    console.error(`${name} didn't start`, String(error));
  }
}

const settings = openSettings();

settings.ready.then(() => {
  void start("Spoof Mode", async () => (await import("./spoof.ts")).startSpoof(settings));
  void start("Type Clipboard", async () => (await import("./typing.ts")).startTyping(settings));
  void start("Reload Every", async () => (await import("./reload.ts")).startReload());
});
