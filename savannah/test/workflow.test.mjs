// The scripts in .github/workflows/savannah.yml, run as GitHub does, and what the whole file has to keep to.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";

const lines = readFileSync(".github/workflows/savannah.yml", "utf8").split("\n");

// Every `run:`, as { text, bash }. bash: it says `shell: bash`, which is also what makes a pipe fail with its first part.
const scripts = lines.flatMap((line, at) => {
  const [, before, rest] = /^(\s*(?:- )?)run: (.*)$/.exec(line) ?? [];
  if (before === undefined) return [];
  const inside = (l) => !l.trim() || l.length - l.trimStart().length > before.length;
  const end = lines.findIndex((l, i) => i > at && !inside(l));
  const text = rest === "|" ? lines.slice(at + 1, end < 0 ? undefined : end).map((l) => l.slice(before.length + 2)).join("\n") : rest;
  let first = at;
  while (!/^\s*- /.test(lines[first])) first--;
  return [{ text, bash: lines.slice(first, at).some((l) => /^\s*(- )?shell: bash$/.test(l)) }];
});
const script = (part) => scripts.find(({ text }) => text.includes(part));

// Runs one with a stand-in for gh. Returns how it ended and what gh was asked.
function run(t, { text, bash }, gh, env = {}) {
  const dir = mkdtempSync(join(tmpdir(), "savannah-workflow-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "bin"));
  writeFileSync(join(dir, "bin/gh"), `#!/bin/sh\necho "$@" >>"${dir}/asked"\n${gh}\n`);
  chmodSync(join(dir, "bin/gh"), 0o755);
  mkdirSync(join(dir, "release-files"));
  writeFileSync(join(dir, "release-files/SHA256SUMS"), "");
  writeFileSync(join(dir, "bin/sha256sum"), "#!/bin/sh\n");
  chmodSync(join(dir, "bin/sha256sum"), 0o755);
  const { status } = spawnSync("bash", [...(bash ? ["--noprofile", "--norc", "-eo", "pipefail"] : ["-e"]), "-c", text],
    { cwd: dir, encoding: "utf8", env: { ...process.env, PATH: join(dir, "bin") + delimiter + process.env.PATH, GH_REPO: "me/savannardia", GITHUB_STEP_SUMMARY: "/dev/null", ...env } });
  return { status, asked: readFileSync(join(dir, "asked"), "utf8") };
}

test("the job that turns Ardia's workflows off is only green when it did", (t) => {
  const quiet = script("gh workflow disable");
  assert.equal(run(t, quiet, `[ "$2" != list ] || printf '1 One\\n2 Two\\n'`).asked.match(/disable/g).length, 2);
  assert.notEqual(run(t, quiet, "exit 1").status, 0, "without a list");
  assert.notEqual(run(t, quiet, `[ "$2" != list ] || { printf '1 One\\n2 Two\\n'; exit; }\n[ "$3" != 1 ]`).status, 0, "with one that stays on");
  assert.equal(run(t, quiet, "exit 0").status, 0, "with none to turn off");
});

test("a draft is only made when GitHub said there is none", (t) => {
  const make = script("gh release create");
  const env = { TAG: "savannardia-v1.2.3-1" };
  const made = run(t, make, "exit 0", env);
  assert.equal(made.status, 0);
  assert.match(made.asked, /release create savannardia-v1\.2\.3-1 .*--draft --verify-tag/);
  for (const gh of [`[ "$1" != api ]`, `[ "$1" != api ] || echo 12`]) {
    const { status, asked } = run(t, make, gh, env);
    assert.notEqual(status, 0);
    assert.doesNotMatch(asked, /release create/);
  }
});

test("nothing from outside is put into a script, and every action is one exact version", () => {
  assert.ok(scripts.length > 20);
  for (const { text } of scripts) assert.doesNotMatch(text, /\$\{\{/);
  for (const line of lines) {
    const used = /uses: (\S+)/.exec(line)?.[1];
    if (used && !used.startsWith("./")) assert.match(used, /@[0-9a-f]{40}$/);
  }
});

test("only these jobs may write, and only this", () => {
  assert.match(lines.join("\n"), /^permissions:\n {2}contents: read\n\n/m);
  let job;
  const may = [];
  for (const line of lines.slice(lines.indexOf("jobs:"))) {
    job = /^ {2}(\w+):$/.exec(line)?.[1] ?? job;
    const right = /^ {6}([\w-]+: write)$/.exec(line)?.[1];
    if (right) may.push(`${job} ${right}`);
  }
  assert.deepEqual(may, ["provenance attestations: write", "provenance id-token: write", "release contents: write", "quiet actions: write"]);
  assert.doesNotMatch(lines.join("\n"), /write-all/);
});

test("no variable of the workflow is one that Ardia's own tests read", () => {
  for (const line of lines) assert.doesNotMatch(line, /^\s+(SEED|ITERATIONS): /);
});

test("only a release is compiled on a machine whose minutes are counted", () => {
  const counted = lines.filter((line) => /runs-on:.*blacksmith|vars\./.test(line));
  assert.deepEqual(counted.map((line) => line.trim()), ["runs-on: ${{ (github.ref_type == 'tag' || inputs.dry_run) && 'blacksmith-8vcpu-windows-2025' || 'windows-2025' }}"]);
});
