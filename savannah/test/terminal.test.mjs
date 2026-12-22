import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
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

test("no agent starts with a shell or with servers other than the browser's", () => {
  const agents = read("terminal/Agents.swift");
  const part = (from, to) => agents.split(from)[1].split(to)[0];
  assert.match(part("case .claude:\n            return", "case .codex"), /"--restricted", "--strict-mcp-config"/);
  const codex = part("// It adds to the servers", "case .opencode");
  for (const word of ["shell_tool", "unified_exec", "plugins", "hooks", "computer_use", "browser_use", "tui_workspace", "codex_tui={", "enabled=false", "read-only"]) {
    assert.ok(codex.includes(word), word);
  }
  assert.match(part("// It adds to the servers", "case .opencode"), /else \{ Agent\.stop\(/);
  assert.match(part("case .opencode:\n            let settings", "case .agy"), /"\*": "ask"[^]*"bash": "deny"/);
  assert.match(part("offerServer(path)\n", "}\n"), /"--sandbox"[^]*command\(\*\)/);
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

test("dragging the terminal's edge doesn't drag the window", () => {
  const panel = read("src/ui/terminal.rs");
  for (const id of ["savannah-terminal", "savannah-terminal-edge"]) {
    assert.match(panel.split(`.id("${id}")`)[1].split(".absolute()")[0], /\.occlude\(\)/, id);
  }
});
