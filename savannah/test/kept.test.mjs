// savannah/release/kept.sh: another input is another name, and only our own runs are believed.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";

function machine(t) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "savannah-kept-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const env = { ...process.env, PATH: join(dir, "bin") + delimiter + process.env.PATH, GIT_CONFIG_GLOBAL: "/dev/null",
    GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@localhost", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@localhost",
    RUNNER_OS: "Linux", RUNNER_ARCH: "X64", ImageOS: "ubuntu24", ImageVersion: "1", GITHUB_REPOSITORY: "me/savannardia",
    GITHUB_OUTPUT: join(dir, "output"), RUNNER_TEMP: dir, HUB: dir };
  const put = (name, text, mode) => {
    mkdirSync(join(dir, name, ".."), { recursive: true });
    writeFileSync(join(dir, name), text);
    if (mode) chmodSync(join(dir, name), mode);
  };
  const git = (...args) => execFileSync("git", args, { cwd: dir, env, encoding: "utf8", stdio: "pipe" });
  for (const file of ["savannah/release/kept.sh", "savannah/release/windows.ps1", "savannah/linux/commands.sh", "savannah/terminal/program/build.sh"]) {
    mkdirSync(join(dir, file, ".."), { recursive: true });
    cpSync(file, join(dir, file));
  }
  put("bin/dpkg-query", '#!/bin/sh\ncat "$HUB/packages"\n', 0o755);
  put("packages", "mold 1\n");
  // Stands in for GitHub: found.json is its list, kept.zip what it holds.
  put("bin/gh", '#!/bin/sh\ncase "$2" in *zip) cat "$HUB/kept.zip" ;; *) jq -r "$4" "$HUB/found.json" ;; esac\n', 0o755);
  put("found.json", '{"artifacts":[]}');
  put("savannah/src/app.rs", "one");
  put("savannah/icons/mark.svg", "one");
  put("savannah/README.md", "one");
  put(".gitignore", "build/\nbin/\noutput\npackages\nkept-*.txt\nfound.json\nkept.zip\nkept/\n");
  const commit = () => { git("add", "-A"); git("commit", "-qm", "x"); };
  git("init", "-q");
  commit();
  put("build/tree/ardia.rs", "one");
  const tree = (...args) => execFileSync("git", ["-C", join(dir, "build/tree"), ...args], { env, stdio: "pipe" });
  tree("init", "-q");
  const patched = () => { tree("add", "-A"); tree("commit", "-qm", "x"); };
  patched();
  const kept = (...args) => spawnSync("savannah/release/kept.sh", args, { cwd: dir, env, encoding: "utf8" });
  const get = (what = "app") => {
    writeFileSync(env.GITHUB_OUTPUT, "");
    const { status, stderr } = kept("get", what);
    assert.equal(status, 0, stderr);
    return Object.fromEntries(readFileSync(env.GITHUB_OUTPUT, "utf8").trim().split("\n").map((line) => line.split("=")));
  };
  return { dir, env, put, commit, patched, kept, get };
}

test("another input is another name, and what isn't one changes nothing", (t) => {
  const { env, put, commit, patched, get } = machine(t);
  const names = [get().name];
  const same = (why) => assert.equal(get().name, names.at(-1), why);
  const other = (why) => { const { name } = get(); assert.ok(!names.includes(name), why); names.push(name); };
  same("twice the same");
  put("savannah/README.md", "two"); commit(); same("a document");
  put("savannah/plugin/plugin.json", "{}"); commit(); same("the plugin, which is packed beside it");
  put("build/tree/.github/workflows/savannah.yml", "on: push"); patched(); same("the workflow");
  put("savannah/src/app.rs", "two"); commit(); other("our source");
  put("savannah/icons/mark.svg", "two"); commit(); other("a picture in it");
  put("build/tree/ardia.rs", "two"); patched(); other("a patch, or a new Ardia");
  put("build/tree/ardia.rs", "three"); other("an edit that is in no commit");
  put("packages", "mold 2\n"); other("a compiler or library of the machine");
  env.ImageVersion = "2"; other("the machine");
  env.RUSTFLAGS = "-C opt-level=0"; other("how it is compiled");
  env.CARGO_PROFILE_RELEASE_LTO = "off"; other("a profile");
  put("savannah/release/windows.ps1", "cargo build --release --features x"); commit(); other("the command");
  assert.match(names[0], /^kept-app-Linux-X64-[0-9a-f]{24}$/);
  const library = get("terminal").name;
  put("savannah/src/app.rs", "three"); commit();
  assert.equal(get("terminal").name, library);
  put("savannah/terminal/program/build.sh", `${readFileSync("savannah/terminal/program/build.sh", "utf8")}\n`); commit();
  assert.notEqual(get("terminal").name, library);
  const lists = get("blocker").name;
  put("savannah/src/app.rs", "four"); commit();
  put("build/tree/crates/ardia-ui/src/lib.rs", "one"); patched();
  assert.equal(get("blocker").name, lists);
  put("build/tree/crates/ardia-app/resources/ubo.sh", "UBO_VERSION=2"); patched();
  const next = get("blocker").name;
  assert.notEqual(next, lists);
  put("build/tree/engine/patches/series", "one"); patched();
  assert.notEqual(get("blocker").name, next);
});

test("only what a run of this repository kept is taken", (t) => {
  const { dir, put, get } = machine(t);
  put("kept/libardia_app_host.so", "compiled");
  execFileSync("zip", ["-q", "../kept.zip", "libardia_app_host.so"], { cwd: join(dir, "kept") });
  const hub = (...artifacts) => put("found.json", JSON.stringify({ artifacts }));
  const here = { id: 1, expired: false, workflow_run: { repository_id: 7, head_repository_id: 7 } };
  hub({ ...here, workflow_run: { repository_id: 7, head_repository_id: 8 } }, { ...here, expired: true });
  assert.equal(get().found, undefined);
  assert.ok(!existsSync(join(dir, "build/kept")));
  hub(here);
  assert.equal(get().found, "yes");
  assert.equal(readFileSync(join(dir, "build/kept/libardia_app_host.so"), "utf8"), "compiled");
  rmSync(join(dir, "build/kept"), { recursive: true });
  put("kept.zip", "half a file");
  assert.equal(get().found, undefined);
  assert.ok(!existsSync(join(dir, "build/kept")));
});

test("an app that holds a file its name doesn't cover is refused", (t) => {
  const { dir, put, kept } = machine(t);
  put("app.so", "compiled");
  put("fine.d", "/w/app.so: /w/build/tree/crates/a/src/lib.rs /w/build/tree/crates/a/src/../../../savannah/src/ui/../../icons/mark.svg D:\\\\w\\\\savannah\\\\src\\\\app.rs\n");
  assert.equal(kept("keep", "app.so", "fine.d").status, 0);
  assert.equal(readFileSync(join(dir, "build/kept/app.so"), "utf8"), "compiled");
  put("not.d", "/w/app.so: /w/build/tree/crates/a/src/../../../savannah/src/a.rs /w/savannah/src/../plugin/savannah/src/b.json\n");
  put("none.d", "/w/app.so: /w/build/tree/crates/a/src/lib.rs\n");
  for (const [list, why] of [["not.d", /plugin\/savannah\/src\/b\.json/], ["none.d", /names none of our files/]]) {
    const { status, stderr } = kept("keep", "app.so", list);
    assert.notEqual(status, 0);
    assert.match(stderr, why);
  }
});
