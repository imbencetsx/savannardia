// savannah/release/warm.sh and affected.sh: what a push doesn't have to compile, and where it doesn't have to run.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";

const has = (program) => { try { execFileSync(program, ["--version"], { stdio: "ignore" }); return true; } catch { return false; } };

test("only a file whose contents differ is newer than what was compiled", (t) => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "savannah-warm-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const env = { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@localhost", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@localhost" };
  const put = (name, text) => { mkdirSync(dirname(join(dir, name)), { recursive: true }); writeFileSync(join(dir, name), text); };
  const commit = () => {
    for (const at of [dir, join(dir, "build/tree")]) {
      execFileSync("git", ["init", "-q"], { cwd: at, env });
      execFileSync("git", ["add", "-A"], { cwd: at, env, stdio: "pipe" });
      execFileSync("git", ["commit", "-qm", "x"], { cwd: at, env });
    }
  };
  const warm = (what) => execFileSync("savannah/release/warm.sh", [what], { cwd: dir, env, encoding: "utf8" });
  const old = (name) => statSync(join(dir, name)).mtime.getFullYear() === 2000;
  put(".gitignore", "build/\n");
  put("build/tree/.gitignore", "target/\n");
  mkdirSync(join(dir, "savannah/release"), { recursive: true });
  cpSync("savannah/release/warm.sh", join(dir, "savannah/release/warm.sh"));
  symlinkSync("../../savannah", join(dir, "build/tree/savannah"));
  const same = "build/tree/crates/a/src/a file.rs", edited = "build/tree/crates/a/src/é.rs", ours = "savannah/src/app.rs", icon = "savannah/icons/x.svg";
  const gone = "build/tree/crates/b/js/gone.js", manifest = "build/tree/crates/b/Cargo.toml", added = "savannah/src/ui/new.rs";
  for (const name of [same, edited, ours, icon, gone, manifest]) put(name, "one");
  commit();
  assert.match(warm("use"), /all of it is compiled/);
  assert.ok(!old(same), "nothing is dated back without a build to compare with");
  warm("note");
  warm("use");
  for (const name of [same, edited, ours, icon, manifest, "build/tree/crates/a/src"]) assert.ok(old(name), name);
  put(edited, "two");
  put(ours, "two");
  put(added, "one");
  put(same, "one");
  rmSync(join(dir, gone));
  commit();
  assert.match(warm("use"), /^3 files differ/);
  for (const name of [same, icon]) assert.ok(old(name), name);
  for (const name of [edited, ours, added, manifest]) assert.ok(!old(name), name);
});

test("what a run packs is put in its place by the next, and half of it is not", { skip: !has("zstd") }, (t) => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "savannah-pack-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const env = { ...process.env, HOME: join(dir, "home"), RUNNER_TEMP: join(dir, "temp"), RUNNER_OS: "Linux", GIT_CONFIG_GLOBAL: "/dev/null",
    GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@localhost", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@localhost" };
  const put = (name, text) => { mkdirSync(dirname(join(dir, name)), { recursive: true }); writeFileSync(join(dir, name), text); };
  const kept = ["home/.cargo/git/a", "work/build/ghostty/library-vt-1/b", "work/build/tree/target/x/c"];
  for (const name of kept) put(name, "made");
  put("home/.cargo/credentials.toml", "not ours to pack");
  put("work/build/tree/src/lib.rs", "one");
  put("work/build/tree/.gitignore", "target/\n");
  put("work/.gitignore", "build/\n");
  mkdirSync(join(dir, "work/savannah/release"), { recursive: true });
  mkdirSync(join(dir, "work/savannah/src"));
  mkdirSync(join(dir, "work/savannah/icons"));
  put("work/savannah/src/app.rs", "one");
  cpSync("savannah/release/warm.sh", join(dir, "work/savannah/release/warm.sh"));
  for (const at of ["work", "work/build/tree"]) for (const args of [["init", "-q"], ["add", "-A"], ["commit", "-qm", "x"]]) execFileSync("git", args, { cwd: join(dir, at), env, stdio: "pipe" });
  const warm = (...args) => execFileSync("savannah/release/warm.sh", args, { cwd: join(dir, "work"), env, encoding: "utf8" });
  warm("note");
  warm("pack", join(dir, "all.tar.zst"));
  const fetched = (code) => {
    for (const name of ["home/.cargo", "work/build/ghostty", "work/build/tree/target"]) rmSync(join(dir, name), { recursive: true, force: true });
    put("temp/ahead/warm.log", "from a run\n");
    put("temp/ahead/warm.done", `${code}\n`);
    mkdirSync(join(dir, "temp/ahead/files"), { recursive: true });
    execFileSync("sh", ["-c", 'zstd -qdc "$1" | tar -xf - -C "$2"', "sh", join(dir, "all.tar.zst"), join(dir, "temp/ahead/files")]);
    return warm("use");
  };
  assert.match(fetched(1), /all of it is compiled/);
  for (const name of kept) assert.ok(!existsSync(join(dir, name)), name);
  assert.match(fetched(0), /^0 files differ/m);
  for (const name of kept) assert.ok(existsSync(join(dir, name)), name);
  assert.ok(!existsSync(join(dir, "home/.cargo/credentials.toml")));
});

test("a push only skips a system none of its files can reach", () => {
  const on = (...files) => {
    const said = execFileSync("savannah/release/affected.sh", { input: files.map((f) => `${f}\n`).join(""), encoding: "utf8" });
    return [...(/^windows=yes$/m.test(said) ? ["windows"] : []), ...JSON.parse(/^platforms=(.*)$/m.exec(said)[1])];
  };
  const all = ["windows", "linux", "macos"];
  assert.deepEqual(on(), all, "no list");
  assert.deepEqual(on("savannah/linux/launch", "savannah/release/deb.py"), ["linux"]);
  assert.deepEqual(on("savannah/windows/launch.rs", "savannah/release/windows.ps1"), ["windows"]);
  assert.deepEqual(on("savannah/terminal/Screen.swift", "savannah/dock/build.sh"), ["macos"]);
  assert.deepEqual(on("savannah/test/plugin.test.mjs"), ["macos-tests"]);
  assert.deepEqual(on("savannah/site/build.mjs"), []);
  for (const file of ["savannah/src/app.rs", "savannah/patches/BASE", "savannah.sh", ".github/workflows/savannah.yml", "savannah/release/unix.sh", "savannah/release/warm.sh", "savannah/terminal/program/build.sh", "Cargo.lock", "savannah/never-seen"]) {
    assert.deepEqual(on("savannah/linux/launch", file), all, file);
    assert.deepEqual(on(file), all, file);
  }
  const release = execFileSync("savannah/release/affected.sh", { input: "", encoding: "utf8", env: { ...process.env, RELEASE: "yes" } });
  assert.match(release, /^platforms=\["linux","macos","macos-tests"\]$/m);
});
