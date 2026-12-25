import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";

const version = /^ARDIA_VERSION=(.*)$/m.exec(readFileSync("version.env", "utf8"))[1];
const packages = ["savannardia-macos-arm64.dmg", "savannardia-windows-x64.exe", "savannardia-linux-x64.deb", "savannardia-linux-x64.tar.gz"];

function folder(t) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "savannah-release-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

function candidates(dir, signing = { macos: "ad-hoc", windows: "unsigned" }) {
  mkdirSync(dir, { recursive: true });
  for (const name of packages) writeFileSync(join(dir, name), name);
  for (const [system, how] of Object.entries(signing)) writeFileSync(join(dir, `savannardia-${system}.signing`), `${how}\n`);
}

test("the release manifest rejects missing, altered and mismatched candidates", (t) => {
  const dir = folder(t);
  const run = (...args) => spawnSync("python3", ["savannah/release/verify.py", dir, ...args], { encoding: "utf8" });
  const put = (name, value) => writeFileSync(join(dir, name), value);
  for (const name of packages) {
    candidates(dir);
    rmSync(join(dir, name));
    assert.notEqual(run("--record").status, 0, `without ${name}`);
  }
  candidates(dir, { macos: "ad-hoc", windows: "surely" });
  assert.notEqual(run("--record").status, 0);
  candidates(dir);
  const recorded = run("--record");
  assert.equal(recorded.status, 0, recorded.stderr);
  assert.equal(run().status, 0);
  for (const name of packages) {
    put(name, "changed");
    assert.notEqual(run().status, 0, `with another ${name}`);
    put(name, name);
  }
  assert.equal(run().status, 0);
  for (const field of ["commit", "version", "signing"]) {
    put("SHA256.json", JSON.stringify({ ...JSON.parse(recorded.stdout), [field]: "wrong" }));
    assert.notEqual(run().status, 0, `with another ${field}`);
  }
});

function release(t, signing, tag = `savannardia-v${version}-1`) {
  const dir = folder(t);
  candidates(join(dir, "candidates"), signing);
  assert.equal(spawnSync("python3", ["savannah/release/verify.py", join(dir, "candidates"), "--record"]).status, 0);
  mkdirSync(join(dir, "sources"));
  for (const name of ["ArdiaCore-1-source.tar.xz", "Ardia-1-windows-source.tar.xz"]) writeFileSync(join(dir, "sources", name), name);
  const made = spawnSync("python3", ["savannah/release/notes.py", join(dir, "candidates"), join(dir, "sources"), tag, join(dir, "out")], { encoding: "utf8" });
  return { made, files: join(dir, "out/files"), notes: made.status ? "" : readFileSync(join(dir, "out/notes.md"), "utf8") };
}

test("the release says what it is, and only links to what is attached", (t) => {
  const { made, files, notes } = release(t);
  assert.equal(made.status, 0, made.stderr);
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  const sums = readFileSync(join(files, "SHA256SUMS"), "utf8");
  for (const name of [...packages, "SHA256.json", "ArdiaCore-1-source.tar.xz"]) {
    assert.ok(existsSync(join(files, name)), name);
    assert.match(sums, new RegExp(`^[0-9a-f]{64}  ${name.replaceAll(".", "\\.")}$`, "m"));
  }
  assert.ok(notes.includes(sums.trim()));
  assert.ok(notes.includes(`/tree/${commit}`));
  assert.ok(notes.indexOf("Never ask") < notes.indexOf("## What's new"), "the warning about agents comes first");
  assert.match(notes, /Open Anyway/);
  assert.match(notes, /Run anyway/);
  assert.doesNotMatch(notes, /\{\{|<!--/);
});

test("a signed release leaves out how to get past the warnings", (t) => {
  const { made, notes } = release(t, { macos: "notarized", windows: "authenticode" });
  assert.equal(made.status, 0, made.stderr);
  assert.doesNotMatch(notes, /Open Anyway|Run anyway|com\.apple\.quarantine/);
});

test("the notes refuse another version's tag, and Ardia's", (t) => {
  for (const tag of ["savannardia-v9.9.9-1", `v${version}`, `savannardia-v${version}`, `savannardia-v${version}-0`]) {
    assert.notEqual(release(t, undefined, tag).made.status, 0, tag);
  }
});

test("where to turn off Never ask is where it is", () => {
  const plugin = JSON.parse(readFileSync("savannah/plugin/savannah/plugin.json", "utf8"));
  assert.ok(plugin.contributes.slots.some((s) => s.slot === "settings.section" && s.key === "automations" && s.view === "src/terminal.tsx"));
  const view = readFileSync("savannah/plugin/savannah/src/terminal.tsx", "utf8");
  assert.match(view, /"Terminal and AI agents"/);
  assert.ok(plugin.contributes.slots.some((s) => s.key === "advanced" && s.view === "src/terminal.tsx" && s.export === "Experimental"));
  assert.match(readFileSync("savannah/release/notes.md", "utf8"), /Settings → Advanced → Experimental/);
  assert.match(view, /"Never ask"/);
  assert.match(readFileSync("savannah/release/notes.md", "utf8"), /Settings → Automations → Terminal and AI agents → Never ask/);
});

test("./savannah.sh release only tags a pushed, tested commit of main, and only with --yes", (t) => {
  const dir = folder(t);
  const env = { ...process.env, PATH: join(dir, "bin") + delimiter + process.env.PATH, GIT_CONFIG_GLOBAL: "/dev/null",
    GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@localhost", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@localhost" };
  const ours = join(dir, "ours"), hub = join(dir, "github.com/me/savannardia.git");
  const git = (...args) => execFileSync("git", args, { cwd: ours, env, encoding: "utf8", stdio: "pipe" }).trim();
  const tool = (...args) => {
    const { status, stdout, stderr } = spawnSync("savannah/release/release.sh", args, { cwd: ours, env, encoding: "utf8" });
    return { status, said: stdout + stderr };
  };
  const refuses = (why, ...args) => { const { status, said } = tool(...args); assert.notEqual(status, 0, said); assert.match(said, why); };
  const tags = () => git("ls-remote", "--tags", "origin");

  mkdirSync(join(ours, "savannah/release"), { recursive: true });
  mkdirSync(join(dir, "bin"));
  // Stands in for GitHub: answers with the runs in this file, through the filter it is given.
  const runs = (...workflow_runs) => writeFileSync(join(dir, "runs"), JSON.stringify({ workflow_runs }));
  const html_url = "https://github.com/me/savannardia/actions/runs/1";
  writeFileSync(join(dir, "bin/gh"), `#!/bin/sh\nfor filter; do :; done\nexec jq -r "$filter" "${dir}/runs"\n`);
  chmodSync(join(dir, "bin/gh"), 0o755);
  for (const file of ["release.sh", "notes.md"]) cpSync(join("savannah/release", file), join(ours, "savannah/release", file));
  writeFileSync(join(ours, "version.env"), "ARDIA_VERSION=1.2.3\n");
  execFileSync("git", ["init", "-q", "--bare", "-b", "main", hub], { env });
  git("init", "-q", "-b", "main");
  git("remote", "add", "origin", hub);
  git("add", "-A");
  git("commit", "-qm", "one");
  git("push", "-q", "origin", "main");

  runs();
  refuses(/no green run/);
  runs({ event: "schedule", display_title: "Savannah", html_url }, { event: "workflow_dispatch", display_title: "Try linux (0a1b2c)", html_url });
  refuses(/no green run/);
  // A push is called after its commit, whatever that says.
  runs({ event: "push", display_title: "Try the new icons", html_url });
  refuses(/hasn't been checked on a Mac/, "--yes");
  const checked = () => writeFileSync(join(ours, ".git/savannah-mac-checked"), `${git("rev-parse", "HEAD^{tree}")}\n`);
  checked();
  const looked = tool();
  assert.equal(looked.status, 0, looked.said);
  assert.match(looked.said, /^savannardia-v1\.2\.3-1$/m);
  assert.match(looked.said, /Nothing has been done/);
  assert.equal(tags(), "");

  writeFileSync(join(ours, "new"), "");
  refuses(/commit your changes/, "--yes");
  git("add", "-A");
  git("commit", "-qm", "two");
  refuses(/main here and on GitHub differ/, "--yes");
  refuses(/isn't on main/, "--check-tag", "savannardia-v1.2.3-1");
  git("push", "-q", "origin", "main");
  git("switch", "-qc", "other");
  refuses(/made from main/, "--yes");
  git("switch", "-q", "main");
  refuses(/release \[--yes\]/, "--now");
  refuses(/hasn't been checked on a Mac/, "--yes");
  assert.equal(tags(), "");

  checked();
  assert.equal(tool("--yes").status, 0);
  assert.match(tags(), new RegExp(`^${git("rev-parse", "HEAD")}\\trefs/tags/savannardia-v1\\.2\\.3-1$`));
  refuses(/already savannardia-v1\.2\.3-1/, "--yes");
  assert.equal(tool("--check-tag", "savannardia-v1.2.3-1").status, 0);
  for (const wrong of ["v1.2.3", "savannardia-v1.2.4-1", "savannardia-v1.2.3-01", "savannardia-v1.2.3-1x", "savannardia-v1x2.3-1"]) refuses(/should be/, "--check-tag", wrong);

  git("push", "-q", "origin", "HEAD:refs/tags/savannardia-v1.2.3-9", "HEAD:refs/tags/savannardia-v1.2.3-10", "HEAD:refs/tags/savannardia-v1.2.30-40");
  assert.equal(tool("--next").said.trim(), "savannardia-v1.2.3-11");
});
