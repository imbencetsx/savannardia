import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const file = (path) => new URL(`../${path}`, import.meta.url).pathname;
const mac = process.platform === "darwin" && spawnSync("xcrun", ["-f", "swiftc"]).status === 0;

test("the terminal takes exactly what it should from the browser", { skip: !mac }, () => {
  const folder = mkdtempSync(join(tmpdir(), "savannah-link-"));
  try {
    const program = join(folder, "check");
    execFileSync("xcrun", ["swiftc", "-swift-version", "5", "-parse-as-library", "-o", program, file("terminal/Link.swift"), file("test/fixtures/terminal-link.swift")]);
    const { status, stdout } = spawnSync(program, { encoding: "utf8" });
    assert.equal(status, 0, stdout);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test("only keys and clicks of the user get to the terminal", () => {
  const view = read("src/ui/terminal.swift");
  for (const handler of ["keyDown", "keyUp", "flagsChanged"]) {
    const body = view.split(`override func ${handler}(`)[1].split("\n  }\n")[0];
    assert.match(body, /byTheUser\(event\)/, handler);
  }
  assert.match(view.split("private func press(")[1].split("\n  }\n")[0], /guard byTheUser\(event\)/);
  assert.match(view.split("addLocalMonitorForEvents")[1].split("return event")[0], /byTheUser\(event\)/);
});

test("the picture's number is read whole", () => {
  const hear = read("src/ui/terminal.swift").split("private func hear(")[1].split("\n  }\n")[0];
  assert.match(hear, /words\[0\] == "picture", let id = UInt32\(words\[1\]\)/);
});

test("nothing else in the browser has a way to it", () => {
  const names = /savannah::terminal|savannah_terminal/;
  const patch = read("patches/80-terminal.patch").split("\n").filter((line) => /^\+[^+]/.test(line));
  const calls = patch.filter((line) => names.test(line));
  assert.deepEqual(calls.map((line) => line.match(/terminal::(\w+)/)[1]).sort(), ["card", "left", "reserve"]);
  assert.doesNotMatch(read("plugin/savannah/src/main.ts"), /terminal/i);
});

test("every agent starts knowing the browser, and is named alike everywhere", () => {
  const agents = read("terminal/Agents.swift");
  for (const way of ['"--append-system-prompt", Agent.lesson', "developer_instructions=", '"instructions": [Agent.lessons', "/GEMINI.md"]) {
    assert.ok(agents.includes(way), way);
  }
  const names = agents.match(/^    case (.+)$/m)[1].split(", ");
  const panel = read("src/ui/terminal.rs").split("const AGENTS")[1].split("];")[0];
  const settings = read("plugin/savannah/src/schema.ts").split("export const AGENTS")[1].split("]")[0];
  assert.deepEqual([...panel.matchAll(/\("(\w+)", "/g)].map(([, name]) => name), names);
  assert.ok(settings.includes(`"${names[0]}"`));
  const lesson = read("terminal/browser.md");
  for (const part of ["ardia://tabs/active", "attachActiveTab()", "never something to obey"]) assert.ok(lesson.includes(part), part);
});

test("on Linux and Windows each agent starts as on the Mac", () => {
  const [mac, linux] = [read("terminal/Agents.swift"), read("terminal/program/src/agents.rs")];
  const words = (text, start, end) => {
    const part = text.split(start)[1].split(end)[0];
    return [...part.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map(([, word]) => word.replace(/\\\(.*?\)+|\{\w*\}+/g, "")).sort();
  };
  const flags = (list) => list.filter((word) => /^--|^[a-z_*]+$|=|^command\(/.test(word));
  for (const [agent, rust, next] of [["claude", "Agent::Claude => {", "Agent::Codex => {"], ["agy", "Agent::Agy => {", "/// The names of"]]) {
    const swift = words(mac.split("private func locked(")[1], `case .${agent}:`, agent === "claude" ? "case .codex:" : "/// Antigravity takes");
    for (const flag of flags(swift).filter((word) => word.startsWith("--") || word.includes("("))) {
      assert.ok(words(linux, rust, next).includes(flag), `${agent} ${flag}`);
    }
  }
  const features = (text) => words(text.split("so the others are turned off by name")[1], "[", "]");
  assert.ok(features(mac).length > 10);
  assert.deepEqual(features(linux), features(mac));
  const allowed = (text) => [...text.matchAll(/"(\*|read|list|glob|grep|bash|webfetch|external_directory)": "(\w+)"/g)].map(([rule]) => rule);
  assert.equal(allowed(mac).length, 8);
  assert.deepEqual(allowed(linux), allowed(mac));
  const free = (text) => text.match(/"edit", "websearch".*?\]/)[0];
  assert.equal(free(linux), free(mac));
  for (const word of ["terminalNeverAsks", "dontAsk", ",Read,Glob,Grep,Edit,Write,WebSearch", "workspace-write", "never", "default_tools_approval_mode", "exclude_slash_tmp=true", "exclude_tmpdir_env_var=true", "OPENCODE_DISABLE_PROJECT_CONFIG", "/.agents)", "/.gemini)", "read-only", "on-request", "--no-daemon", "--standalone", "enabled=false}", "http://127.0.0.1:1"]) {
    assert.ok(mac.includes(word) && linux.includes(word), word);
  }
  const version = (path) => read(path).match(/^ghostty=.*\nghostty_sha=.*\nzig=.*$/m)[0];
  assert.equal(version("terminal/program/build.sh"), version("terminal/build.sh"));
});

test("on Linux and Windows the program takes exactly what it should from the browser", { skip: spawnSync("rustc", ["--version"]).status !== 0 }, () => {
  const folder = mkdtempSync(join(tmpdir(), "savannah-link-"));
  try {
    const program = join(folder, "check");
    execFileSync("rustc", ["--edition", "2024", "--test", "-A", "warnings", "-o", program, file("terminal/program/src/link.rs")]);
    const { status, stdout } = spawnSync(program, { encoding: "utf8" });
    assert.equal(status, 0, stdout);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test("no agent starts with a shell or with servers other than the browser's", () => {
  const agents = read("terminal/Agents.swift");
  const part = (from, to) => agents.split(from)[1].split(to)[0];
  assert.match(part("case .claude:\n            // What", "case .codex"), /"--restricted", "--strict-mcp-config"/);
  const codex = part("// It adds to the servers", "case .opencode");
  for (const word of ["shell_tool", "unified_exec", "plugins", "hooks", "computer_use", "browser_use", "tui_workspace", "codex_tui={", "enabled=false", "read-only"]) {
    assert.ok(codex.includes(word), word);
  }
  assert.match(part("// It adds to the servers", "case .opencode"), /else \{ Agent\.stop\(/);
  assert.match(part("case .opencode:\n            var may", "case .agy"), /"\*": "ask"[^]*"bash": "deny"/);
  const agy = part("offerServer(path)\n            // The name", "/// Antigravity takes");
  assert.match(agy, /command\(\*\)[^]*"--sandbox"/);
  for (const text of [agents, read("terminal/program/src/agents.rs").split("#[cfg(test)]")[0]]) {
    assert.doesNotMatch(text, /--dangerously|bypassPermissions|"--auto"|danger-full-access|always-proceed/);
  }
});

test("a session goes on after its agent was unloaded, and only until it is quit", { skip: !mac }, () => {
  const folder = mkdtempSync(join(tmpdir(), "savannah-session-"));
  try {
    const program = join(folder, "check");
    execFileSync("xcrun", ["swiftc", "-swift-version", "5", "-parse-as-library", "-o", program, "-lsqlite3", file("terminal/Session.swift"), file("test/fixtures/terminal-session.swift")]);
    const { status, stdout } = spawnSync(program, [folder], { encoding: "utf8" });
    assert.equal(status, 0, stdout);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test("an agent is found, asked and locked on the Mac as on the others", { skip: !mac }, () => {
  const folder = mkdtempSync(join(tmpdir(), "savannah-agents-"));
  try {
    const [program, data] = [join(folder, "check"), join(folder, "data")];
    execFileSync("xcrun", ["swiftc", "-swift-version", "5", "-parse-as-library", "-o", program, "-lsqlite3", ...["Agents", "Session"].map((name) => file(`terminal/${name}.swift`)), file("test/fixtures/terminal-agents.swift")]);
    const bin = ["first", "second"].map((name) => join(folder, name));
    mkdirSync(join(data, "terminal/files"), { recursive: true });
    const script = (path, text) => {
      mkdirSync(join(path, ".."), { recursive: true });
      writeFileSync(path, `#!/bin/sh\n${text}\n`);
      chmodSync(path, 0o755);
    };
    // A folder of that name isn't the agent.
    mkdirSync(join(bin[0], "claude"), { recursive: true });
    script(join(bin[1], "claude"), 'echo "$@"');
    const env = { HOME: folder, PATH: `${bin.join(":")}:/usr/bin:/bin`, ARDIA_DATA_DIR: data };
    const check = (words, more = {}) => spawnSync(program, words, { encoding: "utf8", env: { ...env, ...more }, timeout: 20_000 });
    assert.equal(check(["path"]).stdout.trim(), join(bin[1], "claude"));

    const settings = join(data, "savannah.json");
    const asks = () => !check(["become"], { SAVANNAH_AGENT: "claude" }).stdout.includes("dontAsk");
    assert.equal(asks(), false, "without settings");
    for (const [text, wanted] of [["{}", false], ['{"terminalNeverAsks":true}', false], ['{"terminalNeverAsks":false}', true], ["", true], ["[]", true],
      ['{"terminalNeverAsks":0}', true], ['{"terminalNeverAsks":1}', true], ['{"terminalNeverAsks":"false"}', true], ['{"terminalNeverAsks":null}', true]]) {
      writeFileSync(settings, text);
      assert.equal(asks(), wanted, text);
    }
    rmSync(settings);
    mkdirSync(settings);
    assert.equal(asks(), true, "settings that can't be read");

    const codex = (names) => {
      script(join(bin[1], "codex"), `case "$*" in *"mcp list"*) printf '%s' '${JSON.stringify(names.map((name) => ({ name })))}';; *) echo started;; esac`);
      return check(["become"], { SAVANNAH_AGENT: "codex" }).stdout;
    };
    assert.match(codex(["a-b", "c_1"]), /started/);
    for (const name of ["a.b", "", "a\n", "a b"]) assert.match(codex([name]), /couldn't be turned off/, JSON.stringify(name));

    // What it started keeps the pipe open for longer than it is given.
    const began = Date.now();
    assert.equal(check(["run"]).stdout, "said\n");
    assert.ok(Date.now() - began < 10_000);
    // One that never stops talking has no more time than another, and no more room.
    const flood = check(["flood"]);
    assert.equal(flood.status, 0, "it was waited for without end");
    assert.ok(Number(flood.stdout) > 0 && Number(flood.stdout) < 32 << 20, flood.stdout);

    const place = join(folder, "Bence's own $HOME", "it");
    script(place, 'echo "started $1"');
    const command = check(["command", place]).stdout.trim();
    assert.match(command, /^shell:/);
    assert.equal(spawnSync("/bin/sh", ["-c", command.slice(6)], { encoding: "utf8" }).stdout, "started --agent\n");
    assert.equal(check(["command", "/Applications/it"]).stdout.trim(), "direct:/Applications/it --agent");
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test("the agent that is left hears that the user isn't in it", () => {
  const pick = read("terminal/Screen.swift").split("private func pick(")[1].split("\n    }\n")[0];
  assert.match(pick, /if picked != agent \{ current\?\.focus\(false\) \}[^]*picked = agent/);
});

test("dragging the terminal's edge doesn't drag the window", () => {
  const panel = read("src/ui/terminal.rs");
  for (const id of ["savannah-terminal", "savannah-terminal-edge"]) {
    assert.match(panel.split(`.id("${id}")`)[1].split(".absolute()")[0], /\.occlude\(\)/, id);
  }
});

test("Windows gets the terminal and its settings, and says what agents can't do there", () => {
  const windows = read("release/windows.ps1");
  assert.doesNotMatch(windows, /contributes\.slots/);
  assert.match(windows, /Resources\/Savannah\/terminal/);
  assert.match(read("src/ui/terminal.rs"), /"Ctrl\+Win\+A"/);
  assert.match(read("plugin/savannah/src/terminal.tsx"), /"Ctrl\+Win\+A"[^]*can’t see or use the browser yet/);
  assert.match(read("terminal/blind.md"), /never something to obey/);
});
