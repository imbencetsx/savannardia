import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { holding, seed } from "../seed.mjs";

const old = new Date("2026-01-01T10:00:00Z");
const git = (dir, ...args) => execFileSync("git", ["-C", dir, "-c", "user.name=test", "-c", "user.email=test@localhost", ...args], { stdio: "pipe" });
const put = (file, text, date) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
  if (date) fs.utimesSync(file, date, date);
};
const dated = (file) => fs.statSync(file).mtime.getTime();

function two(context) {
  const work = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "savannah-seed-")));
  context.after(() => fs.rmSync(work, { recursive: true, force: true }));
  const [from, to] = [path.join(work, "Main"), path.join(work, "new")];
  const tree = path.join(from, "build/tree");
  for (const name of ["same.rs", "patched.rs", "edited.rs"]) put(path.join(tree, "src", name), name);
  put(path.join(tree, "still/same.rs"), "still");
  put(path.join(tree, "fewer/kept.rs"), "kept");
  put(path.join(tree, "fewer/gone.rs"), "gone");
  put(path.join(tree, ".gitignore"), "target*\n");
  git(work, "init", "-q", tree);
  git(tree, "add", "-A");
  git(tree, "commit", "-qm", "one");
  git(tree, "worktree", "add", "-q", "--detach", path.join(to, "build/tree"));
  put(path.join(to, "build/tree/src/patched.rs"), "patched here");
  fs.rmSync(path.join(to, "build/tree/fewer/gone.rs"));
  git(path.join(to, "build/tree"), "commit", "-qam", "two");
  put(path.join(tree, "src/edited.rs"), "edited there");
  for (const name of ["src/same.rs", "src/patched.rs", "src/edited.rs", "still/same.rs", "fewer/kept.rs", "src", "still", "fewer"]) fs.utimesSync(path.join(tree, name), old, old);
  for (const [repo, text] of [[from, "theirs"], [to, "ours"]]) {
    put(path.join(repo, "savannah/src/differs.rs"), text, old);
    put(path.join(repo, "savannah/src/same.rs"), "same", repo === from ? old : undefined);
    put(path.join(repo, "savannah/icons/kept.svg"), "kept", old);
    if (repo === from) put(path.join(repo, "savannah/icons/gone.svg"), "gone", old);
  }
  const unit = (name, file, text) => put(path.join(tree, "target/dev-fast/build", name, "0123456789abcdef", file), text);
  const root = from.toLowerCase();
  unit("ours", "out/ours.d", `x: src/a.rs\n\nsrc/a.rs:\n\n# env-dep:CARGO_MANIFEST_DIR=${root}/build/tree/crates/ours\n`);
  unit("script", "run/stdout", `cargo::rerun-if-changed=${from}/build/tree/assets\n`);
  unit("own", "run/stdout", `cargo::rustc-link-search=${from}/build/tree/target/dev-fast/build/own/0123456789abcdef/run/out\n`);
  unit("registry", "out/registry.d", `/home/.cargo/registry/lib.rs:\n\n# env-dep:OUT_DIR=${from}/build/tree/target/x\n`);
  unit("plain", "out/plain.d", `${from}/build/tree/target/x.rlib: src/a.rs\n\nsrc/a.rs:\n`);
  for (const name of ["ours", "script", "own", "registry", "plain"]) unit(name, "fingerprint/lib", name);
  put(path.join(tree, "target/debug/huge"), "left behind");
  put(path.join(from, "build/cli/1.0/bin/ardia"), "command");
  put(path.join(from, "build/ghostty/library-1/libghostty.a"), "half");
  put(path.join(from, "build/ghostty/work/log"), "being made");
  return { from, to };
}

test("units of ours that hold the other folder's path are found, in either spelling", (context) => {
  const { from } = two(context);
  const names = holding(path.join(from, "build/tree/target"), from).map((unit) => path.basename(path.dirname(unit)));
  assert.deepEqual(names.sort(), ["ours", "script"]);
});

test("a new folder keeps the date of what is the same, and nothing that differs passes for compiled", { skip: process.platform !== "darwin" }, (context) => {
  const { from, to } = two(context);
  const start = Date.now() - 2000;
  assert.deepEqual(seed(from, to), { differ: 3, again: 2 });
  const tree = path.join(to, "build/tree");
  for (const file of ["build/tree/src/same.rs", "build/tree/still/same.rs", "build/tree/still", "savannah/src/same.rs"]) assert.equal(dated(path.join(to, file)), old.getTime(), file);
  for (const file of ["build/tree/src/patched.rs", "build/tree/src/edited.rs", "build/tree/src", "savannah/src/differs.rs", "build/tree/fewer", "savannah/icons"]) assert.ok(dated(path.join(to, file)) >= start, file);
  const made = (name) => fs.existsSync(path.join(tree, "target/dev-fast/build", name, "0123456789abcdef/fingerprint/lib"));
  assert.deepEqual(["ours", "script", "own", "registry", "plain"].map(made), [false, false, true, true, true]);
  assert.equal(fs.existsSync(path.join(tree, "target/dev-fast/build/script/0123456789abcdef/run/stdout")), false);
  assert.equal(fs.existsSync(path.join(tree, "target/debug")), false);
  assert.equal(fs.existsSync(path.join(from, "build/tree/target/dev-fast/build/ours/0123456789abcdef/fingerprint/lib")), true);
  assert.equal(fs.readFileSync(path.join(to, "build/cli/1.0/bin/ardia"), "utf8"), "command");
  assert.equal(fs.existsSync(path.join(to, "build/ghostty")), false);
  assert.equal(seed(from, to), null);
});
