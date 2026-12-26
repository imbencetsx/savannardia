// Drives an installed savannardia on a Linux or Windows test machine, in a visible window: our settings from
// outside and inside, our commands, our shortcut with real keys, and links from other programs. It saves a
// picture of each step. The machine is thrown away afterwards; never run it on one in use.
//   node savannah/test/desktop.mjs LAUNCHER HOME OUT     HOME takes the place of the person's data folders
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, openSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { connectFirst, controlEndpoints } from "../../scripts/verify-packaged-features.mjs";
import { color, difference, picture } from "./picture.mjs";

const windows = process.platform === "win32";
const [launcher, home, out] = process.argv.slice(2).map((path) => resolve(path));
// Not where Linux keeps it by itself: only then does it let a program in without asking somebody at the screen.
const data = windows ? join(home, "savannardia") : join(home, ".local/share/savannardia-driven");
for (const folder of [data, out]) mkdirSync(folder, { recursive: true });
const file = join(data, "savannah.json");
const TYPED = "Lions rest 20 hours a day; (really!) \"yes\" ~ é 🦁 ok";

// MARK: The machine

const env = windows
  ? { ...process.env, LOCALAPPDATA: home }
  : { ...process.env, HOME: home, XDG_CONFIG_HOME: join(home, ".config"), XDG_DATA_HOME: join(home, ".local/share"), XDG_CURRENT_DESKTOP: "" };
Object.assign(env, { ARDIA_TEST_INPUT: "1", ARDIA_DATA_DIR: data });
delete env.ARDIA_BACKGROUND;

/** One PowerShell for the screen, the clipboard and the keys: each new one takes a second to start. */
function powershell() {
  const shell = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", fileURLToPath(new URL("desktop.ps1", import.meta.url))], { stdio: ["pipe", "pipe", "inherit"] });
  const lines = createInterface({ input: shell.stdout })[Symbol.asyncIterator]();
  return async (...order) => {
    shell.stdin.write(`${order.join("\t")}\n`);
    const { value } = await lines.next();
    assert.equal(value, "done", `${order[0]}: ${value}`);
  };
}
const ps = windows ? powershell() : null;
const run = (program, args, options = {}) => execFileSync(program, args, { env, timeout: 30_000, ...options });
const machine = windows
  ? {
      click: (x, y) => ps("click", x, y),
      move: (x, y) => ps("move", x, y),
      copy: (text) => ps("copy", Buffer.from(text).toString("base64")),
      shoot: (path) => ps("shoot", path),
      typeClipboard: () => ps("keys", "11", "10", "39"), // Ctrl, Shift, 9
      rightClick: (x, y) => ps("rightclick", x, y),
      escape: () => ps("keys", "1B"),
    }
  : {
      click: async (x, y) => run("xdotool", ["mousemove", x, y, "click", "1"]),
      copy: async (text) => {
        const holder = spawn("xclip", ["-selection", "clipboard", "-i"], { env, stdio: ["pipe", "ignore", "inherit"] });
        holder.stdin.end(text);
        await sleep(300);
      },
      shoot: async (path) => run("import", ["-window", "root", path]),
      typeClipboard: async () => run("xdotool", ["key", "--clearmodifiers", "ctrl+super+v"]),
      rightClick: async (x, y) => run("xdotool", ["mousemove", x, y, "click", "3"]),
      escape: async () => run("xdotool", ["key", "Escape"]),
    };

async function until(what, ask, seconds = 20) {
  const end = Date.now() + seconds * 1000;
  let last;
  while (Date.now() < end) {
    try {
      const answer = await ask();
      if (answer) return answer;
      last = answer;
    } catch (error) {
      last = error.message;
    }
    await sleep(200);
  }
  throw new Error(`${what}: not after ${seconds} s (${last})`);
}

// MARK: The pages

const visits = [];
let field = "";
const page = readFileSync(new URL("fixtures/desktop.html", import.meta.url));
const server = createServer((request, response) => {
  const { pathname, searchParams } = new URL(request.url, "http://127.0.0.1");
  if (pathname === "/says") {
    if (searchParams.has("field")) field = searchParams.get("field");
    else visits.push({ at: Date.now(), path: searchParams.get("path"), platform: searchParams.get("platform"), agent: request.headers["user-agent"] });
    return response.writeHead(204).end();
  }
  response.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
  if (pathname !== "/slow") return response.end(page);
  response.write(page.subarray(0, page.length / 2)); // stays loading, for the glow
  setTimeout(() => response.end(page.subarray(page.length / 2)), 8000);
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
const site = `http://127.0.0.1:${server.address().port}`;
const seen = (path, since = 0) => visits.slice(since).filter((visit) => visit.path === path);

// MARK: The browser

writeFileSync(join(data, "onboarding.json"), '{"version":1,"startedAt":1,"completedAt":1}');
writeFileSync(join(data, "telemetry.json"), '{"sharing":false,"installId":null,"decidedAt":1,"askDoneAt":1}');
const profile = { id: "default", name: "Demo", color: "#2F8F6B", icon: null, createdAt: 1 };
const frame = [0, 0, 1440, 900];
writeFileSync(
  join(data, "session.json"),
  JSON.stringify({
    version: 2,
    profiles: { default: profile },
    profileOrder: ["default"],
    windows: [{ id: "w1", profileId: "default", incognito: false, sidebarOpen: true, frame, createdAt: 1, tabIds: [], activeTabIds: {} }],
    windowOrder: ["w1"],
    focusedWindowId: "w1",
    tabs: [], groups: [], splits: [], closedTabs: [], closedWindows: [], closedGroups: [], cleanedTabs: [],
    settings: { defaultProfileId: "default", onboardingCompleted: true, cliControl: true, warnBeforeQuitting: false, warnBeforeClosingWindow: false, appearance: "light" },
  }),
);
const set = (doc) => {
  writeFileSync(`${file}.test`, JSON.stringify(doc));
  renameSync(`${file}.test`, file);
};
const settings = () => JSON.parse(readFileSync(file, "utf8"));
const log = openSync(join(out, "browser.log"), "a");
const started = spawn(launcher, [], { env, detached: true, stdio: ["ignore", log, log] });
started.unref();

const endpoints = () => controlEndpoints({ platform: windows ? "windows" : "linux", attachData: data });
const control = await until("the control connection", () => connectFirst(endpoints()), 90);
const ask = (method, params) => control.call(method, params);
const command = (name) => ask("run", { command: name });

// MARK: The checks

const results = [];
let only = 0;
async function check(name, body) {
  try {
    const note = await body();
    results.push(`ok    ${name}${note ? `: ${note}` : ""}`);
  } catch (error) {
    results.push(`FAIL  ${name}: ${error.message}`);
    await machine.shoot(join(out, `failed-${++only}.png`)).catch(() => {});
  }
  console.log(results.at(-1));
}
async function shoot(name) {
  await sleep(700);
  const path = join(out, `${name}.png`);
  await machine.shoot(path);
  return picture(readFileSync(path));
}
/** That a setting shows: the window drawn with it differs from the one without. */
async function shows(name, doc, base, settle = async () => {}) {
  set(doc);
  await settle();
  const changed = difference(base, await shoot(name));
  assert.ok(changed > 40, `only ${changed} pixels changed`);
  return `${changed} pixels changed`;
}

await until("the window", async () => (await ask("status")).windows > 0, 60);
await check("our commands are there", () =>
  until("commands", async () => {
    const names = JSON.stringify(await ask("commands"));
    return ["toggleSpoof", "typeClipboard", "reload.1", "reload.off"].every((name) => names.includes(`savannah.${name}`));
  }),
);
await check("tiles and fields start without outlines", async () => {
  assert.equal((await ask("settings.get", { keys: ["elementOutlines"] })).elementOutlines, false);
});
await check("the plugin is the one installed with the app", () => existsSync(join(data, "Plugins/savannah/.savannah-build")));

const { tab } = await ask("new_tab", { url: `${site}/plains` });
let rivers;
await check("a page opens, and is told the real system", async () => {
  const [visit] = await until("the page", () => seen("/plains")[0] && seen("/plains"));
  assert.match(visit.platform, windows ? /^Win/ : /^Linux/);
  return visit.platform;
});
for (const path of ["/rivers", "/birds"]) {
  const opened = await ask("new_tab", { url: site + path, background: true });
  if (path === "/rivers") rivers = opened.tab;
}
// A minute is the shortest it can be told, so it runs beside the rest, in a tab the rest leaves alone.
let reloading;
await check("Reload Every starts", async () => {
  await ask("activate_tab", { tab: rivers });
  await until("the page", () => seen("/rivers").length);
  await sleep(1000);
  reloading = Date.now();
  await command("savannah.reload.1");
  await shoot("toast");
  await sleep(5500); // until the toast is gone
});
await ask("activate_tab", { tab });
await sleep(1500);
const light = await shoot("window-light");

await check("a link another program opens comes here", async () => {
  const link = `${site}/from-outside?a=1&b=two%20words`;
  if (windows) {
    const key = "HKCU\\Software\\Classes\\SavannardiaHTM\\shell\\open\\command";
    const line = String(run("reg", ["query", key, "/ve"])).match(/REG_SZ\s+(.*)/)[1].trim();
    assert.match(line, /Savannardia\.exe" --single-argument %1$/);
    const [, program, rest] = line.match(/^"([^"]+)" (.*)$/);
    spawn(program, [rest.replace("%1", link)], { env, detached: true, windowsVerbatimArguments: true, stdio: "ignore" }).unref();
  } else {
    for (const scheme of ["http", "https"]) run("xdg-mime", ["default", "savannardia.desktop", `x-scheme-handler/${scheme}`]);
    assert.equal(String(run("xdg-mime", ["query", "default", "x-scheme-handler/https"])).trim(), "savannardia.desktop");
    spawn("xdg-open", [link], { env, detached: true, stdio: "ignore" }).unref();
  }
  await until("the link", () => seen("/from-outside").length);
  const tabs = JSON.stringify(await ask("list_tabs"));
  assert.ok(tabs.includes("two%20words"), "the whole address arrived");
  // It is in a small window of its own, which the rest would go to while it is there.
  const all = (value) => (value && typeof value === "object" ? [value, ...Object.values(value).flatMap(all)] : []);
  const opened = all(await ask("list_tabs")).find((one) => one.id && one.url === link);
  await ask("close_tab", { tab: opened.id });
  await sleep(1500);
  await ask("activate_tab", { tab });
});

if (!windows)
  await check("the savannardia command and its MCP server", async () => {
    const [me, tools] = ["/usr/local/bin/savannardia", join(out, "../fake-bin")];
    assert.match(String(run(me, ["tabs"])), /plains/i);
    const mcp = spawn(me, ["mcp"], { env, stdio: ["pipe", "pipe", "inherit"] });
    const answers = createInterface({ input: mcp.stdout })[Symbol.asyncIterator]();
    const tell = (message) => mcp.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
    tell({ id: 1, method: "initialize", params: { protocolVersion: "2025-03-26", capabilities: {}, clientInfo: { name: "test", version: "1" } } });
    await answers.next();
    tell({ method: "notifications/initialized" });
    tell({ id: 2, method: "tools/list" });
    const { result } = JSON.parse((await answers.next()).value);
    mcp.kill();
    assert.ok(result.tools.length);
    // A stand-in for Claude, to see what it would be told to add.
    mkdirSync(tools, { recursive: true });
    writeFileSync(join(tools, "claude"), `#!/bin/sh\necho "$@" >>"${tools}/told"\n`, { mode: 0o755 });
    run(me, ["mcp", "install", "--client", "claude"], { env: { ...env, PATH: `${tools}:${env.PATH}` } });
    assert.match(readFileSync(join(tools, "told"), "utf8"), /mcp add --scope user savannardia -- \/usr\/local\/bin\/savannardia mcp/);
    return result.tools.map((tool) => tool.name).join(", ");
  });

const spoofed = { spoof: { sites: [{ host: "127.0.0.1" }], platform: "macos64", browser: "edge" }, typing: { speed: 10 } };
await check("Spoof Mode, turned on in the settings file, reloads the page as the chosen browser", async () => {
  const before = visits.length;
  set(spoofed);
  const visit = await until("the page again", () => seen("/plains", before).at(-1), 40);
  assert.equal(visit.platform, "MacIntel");
  assert.match(visit.agent, /Macintosh.* Edg\//);
  return visit.agent;
});
let spoofedLast = 0;
await check("Spoof Mode's command turns it off and on, and the file keeps the rest", async () => {
  await command("savannah.toggleSpoof");
  await until("off", () => settings().spoof.sites.length === 0);
  await sleep(800);
  const before = visits.length;
  await command("savannah.toggleSpoof");
  await until("on", () => settings().spoof.sites[0]?.host === "127.0.0.1");
  assert.equal(settings().spoof.browser, "edge");
  await until("the page as that browser again", () => seen("/plains", before).at(-1)?.platform === "MacIntel");
  await until("and the other", () => seen("/rivers", before).at(-1)?.platform === "MacIntel");
  spoofedLast = Date.now();
});
// On Linux the folder of its own gives the plugin a clipboard of its own, which nothing can be put on from here.
if (windows) await check("Type Clipboard types with its own keys", async () => {
  await sleep(2500);
  await machine.copy(TYPED);
  await until("the page to load again", () => seen("/plains").at(-1).platform === "MacIntel");
  await clickField();
  await machine.typeClipboard();
  await shoot("typing");
  if (!field) {
    await command("savannah.typeClipboard");
    await until("anything at all, by the keys or the command", () => field, 10);
    throw new Error("its command types, its keys don't");
  }
  await until(`"${TYPED}"`, () => field === TYPED, 30).catch((error) => assert.fail(`${error.message}; typed: ${field}`));
  return `${[...TYPED].length} characters`;
});
async function clickField() {
  await ask("activate_tab", { tab });
  await sleep(500);
  await machine.click("900", "240");
  await sleep(500);
}
await check("the page's menu has Reload Every", async () => {
  // Not while it loads: no menu comes then, and Escape stops the loading, even one that starts a moment later.
  await sleep(1500);
  const page = await shoot("page");
  await machine.rightClick("900", "640");
  const changed = difference(page, await shoot("page-menu"));
  await machine.escape();
  await sleep(700);
  assert.ok(changed > 5000, `no menu: only ${changed} pixels changed`);
});

// Where the window opens on the screen of GitHub's machine, which is 1440 by 900.
const WINDOW = { left: 80, top: 13, right: 1360 };
const at = (x, y) => [String(x), String(WINDOW.top + y)];
if (windows) await check("the page's corners are round, and the frame around it is seen through them", async () => {
  await machine.move("900", "400");
  await sleep(1000);
  const seen = await shoot("window-rested");
  const middle = seen.width >> 1;
  // Below its picture the page has one colour.
  const [row, inside] = [600, color(seen, middle, 600)];
  const same = (x, y) => color(seen, x, y).every((part, index) => Math.abs(part - inside[index]) < 5);
  let [left, right, foot] = [middle, middle, row];
  while (same(left - 1, row)) left--;
  while (same(right + 1, row)) right++;
  while (same(middle, foot + 1)) foot++;
  assert.ok(left > WINDOW.left + 150 && right < WINDOW.right && foot > row + 100, `the page is from ${left} to ${right} and down to ${foot}`);
  for (const [edge, inward] of [[left, 1], [right, -1]]) {
    assert.ok(!same(edge, foot) && !same(edge + inward, foot - 1), `square at ${edge}, ${foot}`);
    assert.ok(same(edge + 5 * inward, foot - 5) && same(edge + 12 * inward, foot), `cut too far at ${edge}, ${foot}`);
  }
  return `at ${left} and ${right}, ${foot}`;
});
if (windows) await check("the window's buttons come at its top edge, over a page that stays still, and leave again", async () => {
  await machine.move("900", "400");
  await sleep(1000);
  const page = await shoot("window-rested");
  // One step at a time, as a hand does it: the edge is only a few pixels high.
  for (const y of [70, 30, 4]) {
    await machine.move(...at(900, y));
    await sleep(60);
  }
  const buttons = await shoot("window-buttons");
  const came = difference(page, buttons, { bottom: WINDOW.top + 34 });
  const moved = difference(page, buttons, { top: WINDOW.top + 50 });
  await machine.move(...at(WINDOW.right - 20, 14));
  const close = await shoot("window-buttons-close");
  await machine.move("900", "400");
  await sleep(1000);
  const left = difference(page, await shoot("window-buttons-gone"));
  assert.ok(came > 1500, `no buttons: only ${came} pixels changed`);
  assert.ok(moved < 200, `the page moved: ${moved} pixels changed`);
  assert.ok(difference(buttons, close, { bottom: WINDOW.top + 34 }) > 1000, "the close button is not red under the pointer");
  assert.ok(left < 200, `they stayed: ${left} pixels differ`);
  return `${came} pixels changed`;
});
if (windows) await check("a sidebar on the right has the window's buttons in its first row, and a menu for the rest", async () => {
  const left = await shoot("window-left");
  await ask("settings.set", { values: { sidebarSide: "right" } });
  await sleep(1500);
  const right = await shoot("window-right");
  assert.ok(difference(left, right) > 100_000, "the sidebar did not change sides");
  await machine.click(...at(WINDOW.right - 280 + 127, 24));
  const menu = difference(right, await shoot("window-right-menu"));
  await machine.escape();
  await command("toggleSidebar");
  await machine.move("900", "400");
  await sleep(1000);
  const hidden = await shoot("window-right-hidden");
  await machine.move(...at(WINDOW.right - 1, 440));
  await sleep(800);
  const floating = difference(hidden, await shoot("window-right-floating"));
  await machine.move("900", "400");
  await command("toggleSidebar");
  await ask("settings.set", { values: { sidebarSide: "left" } });
  await sleep(1500);
  assert.ok(menu > 3000, `no menu: only ${menu} pixels changed`);
  assert.ok(floating > 50_000, `no sidebar at the edge: only ${floating} pixels changed`);
  return `${menu} pixels of menu`;
});
await check("the settings show in the window", async () => {
  await sleep(5500); // until Spoof Mode's toast is gone
  const base = await shoot("settings-standard");
  const notes = [
    await shows("nav-icons-large", { ...spoofed, navIconSize: 24 }, base),
    await shows("nav-icons-ardia", { ...spoofed, navIconSize: null }, base),
  ];
  set(spoofed);
  return notes.join("; ");
});
await check("the new tab bar", async () => {
  await command("newTab");
  const base = await shoot("new-tab-bar");
  // It keeps the colours it was opened with.
  const again = async () => {
    await machine.escape();
    await sleep(500);
    await command("newTab");
  };
  const notes = [];
  for (const [name, change] of [
    ["bar-lifted-wide", { barLift: 30, barWidth: 900 }],
    ["bar-colorless", { glassColor: 0 }],
    ["bar-untinted", { tintedGlass: false }],
    ["bar-start-none", { startPages: "none" }],
  ]) notes.push(`${name} ${await shows(name, { ...spoofed, ...change }, base, again)}`);
  set(spoofed);
  await machine.escape();
  return notes.join("; ");
});
await check("the glow while a page loads", async () => {
  await ask("new_tab", { url: `${site}/slow` });
  await sleep(1200);
  await shoot("glow");
  await ask("activate_tab", { tab });
});
for (const pane of ["appearance", "advanced"]) {
  await check(`our settings in ${pane}`, async () => {
    await ask("open_url", { url: `ardia://settings/${pane}` });
    await sleep(2000);
    await shoot(`settings-${pane}`);
  });
}
await check("dark", async () => {
  await ask("settings.set", { values: { appearance: "dark" } });
  await ask("activate_tab", { tab });
  await sleep(1500);
  const changed = difference(light, await shoot("window-dark"));
  assert.ok(changed > 100_000, `only ${changed} pixels changed`);
});
await check("Reload Every reloads the page after a minute", async () => {
  // Spoof Mode reloads it as well, long before that.
  const by = Math.max(reloading + 59_000, spoofedLast);
  await until("a reload", () => seen("/rivers").some(({ at }) => at > by), Math.max(5, 65 + (by - Date.now()) / 1000));
  await ask("activate_tab", { tab: rivers });
  await command("savannah.reload.off");
});
await check("it quits", async () => {
  await ask("quit").catch(() => {});
  await until("the end", async () => {
    try {
      (await connectFirst(endpoints(), { connectTimeoutMs: 500 })).close?.();
      return false;
    } catch {
      return true;
    }
  }, 30);
});

writeFileSync(join(out, "checks.txt"), `${results.join("\n")}\n`);
process.exit(results.some((line) => line.startsWith("FAIL")) ? 1 : 0);
