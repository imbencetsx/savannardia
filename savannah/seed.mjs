// Gives a new build/tree what another one has already compiled: seed.mjs FROM_REPO TO_REPO
// The copies share their disk space (APFS). Cargo goes by a file's date, so a source that is the same in both gets
// the date it was compiled at, and one that differs gets today's. Units of ours that hold FROM's path are made again.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const kept = ["dev-fast", "release", "gpui-app-icon", "gpui-hsts-preload", "gpui-ubo", "gpui-ubol-webkit", ".rustc_info.json"];

function git(dir, ...args) {
  const run = spawnSync("git", ["-C", dir, ...args], { encoding: "utf8", maxBuffer: 1 << 28 });
  if (run.status !== 0) throw new Error(run.stderr.trim());
  return run.stdout.split("\0").filter(Boolean);
}

const stat = (file) => fs.lstatSync(file, { throwIfNoEntry: false });

function files(dir, below = "") {
  return fs.readdirSync(path.join(dir, below), { withFileTypes: true }).flatMap((entry) => {
    const name = path.join(below, entry.name);
    return entry.isDirectory() ? files(dir, name) : entry.isFile() ? [name] : [];
  });
}

const same = (a, b) => stat(a)?.isFile() && stat(a).size === stat(b).size && fs.readFileSync(a).equals(fs.readFileSync(b));

// Dates every file in `names`, and the folders in which nothing differs or is `gone`: a build script may watch a whole folder.
function date(from, to, names, differs, gone) {
  const now = new Date();
  const changed = new Set();
  const folders = new Set();
  for (const name of names) {
    const old = stat(path.join(from, name));
    const other = differs(name) || !old;
    const file = path.join(to, name);
    if (stat(file)?.isFile()) fs.utimesSync(file, other ? now : old.atime, other ? now : old.mtime);
    for (let dir = path.dirname(name); dir !== "."; dir = path.dirname(dir)) {
      folders.add(dir);
      if (other) changed.add(dir);
    }
  }
  for (const name of gone) for (let dir = path.dirname(name); dir !== "."; dir = path.dirname(dir)) changed.add(dir);
  for (const dir of folders) {
    const old = stat(path.join(from, dir));
    if (old && !changed.has(dir)) fs.utimesSync(path.join(to, dir), old.atime, old.mtime);
  }
  return names.filter(differs).length;
}

// Units whose result can hold `root`. The Mac's disk ignores case, so the same folder may be spelled two ways.
export function holding(target, root) {
  const here = `${root.toLowerCase()}/`;
  const found = [];
  for (const profile of ["dev-fast", "release"]) {
    const build = path.join(target, profile, "build");
    if (!stat(build)) continue;
    for (const crate of fs.readdirSync(build)) {
      if (!stat(path.join(build, crate)).isDirectory()) continue;
      for (const hash of fs.readdirSync(path.join(build, crate))) {
        const unit = path.join(build, crate, hash);
        const texts = [];
        for (const part of ["out", "run"]) {
          if (!stat(path.join(unit, part))) continue;
          for (const name of fs.readdirSync(path.join(unit, part))) {
            if (name.endsWith(".d") || name === "stdout" || name === "output") texts.push([name, fs.readFileSync(path.join(unit, part, name), "utf8").toLowerCase()]);
          }
        }
        const own = `${path.sep}build${path.sep}${crate}${path.sep}${hash}${path.sep}`.toLowerCase();
        const holds = texts.some(([name, text]) => {
          if (!name.endsWith(".d")) return text.split("\n").some((line) => line.includes(here) && !line.includes(own));
          // A crate from the registry only includes what its build script wrote, which is in the copy too.
          const ours = text.split("\n").some((line) => line.endsWith(":") && (!line.startsWith("/") || line.startsWith(here)));
          return ours && text.split("\n").some((line) => line.startsWith("# env-dep:") && line.includes(here));
        });
        if (holds) found.push(unit);
      }
    }
  }
  return found;
}

// The terminal's library and Ardia's command, each made once for a version its folder is named after.
function parts(fromRepo, toRepo) {
  for (const name of ["cli", "ghostty"]) {
    const [from, to] = [fromRepo, toRepo].map((repo) => path.join(repo, "build", name));
    // work is there while the library is being made.
    if (!stat(from) || stat(to) || stat(path.join(from, "work"))) continue;
    if (spawnSync("cp", ["-cRp", from, `${to}.seed`]).status === 0) fs.renameSync(`${to}.seed`, to);
    else fs.rmSync(`${to}.seed`, { recursive: true, force: true });
  }
}

export function seed(fromRepo, toRepo) {
  const from = path.join(fromRepo, "build/tree");
  const to = path.join(toRepo, "build/tree");
  const target = path.join(to, "target");
  if (stat(target) || !stat(path.join(from, "target"))) return null;
  parts(fromRepo, toRepo);
  const work = `${target}.seed`;
  fs.rmSync(work, { recursive: true, force: true });
  fs.mkdirSync(work);
  try {
    const there = kept.filter((name) => stat(path.join(from, "target", name))).map((name) => path.join(from, "target", name));
    const copy = spawnSync("cp", ["-cRp", ...there, work], { encoding: "utf8" });
    if (copy.status !== 0) throw new Error(copy.stderr.trim().split("\n")[0]);
    const again = holding(work, fs.realpathSync(fromRepo));
    // All of it: by what is left, cargo would take the units that use it for ready, and only make them in the build after.
    for (const unit of again) fs.rmSync(unit, { recursive: true, force: true });

    const [a, b] = [from, to].map((dir) => git(dir, "rev-parse", "HEAD")[0].trim());
    const other = new Set([
      ...git(to, "diff", "--name-only", "--no-renames", "-z", a, b),
      ...git(from, "diff", "--name-only", "--no-renames", "-z", "HEAD"),
      ...git(to, "diff", "--name-only", "--no-renames", "-z", "HEAD"),
    ]);
    const names = git(to, "ls-files", "-z");
    let differ = date(from, to, names, (name) => other.has(name), other.difference(new Set(names)));
    const [ours, theirs] = [toRepo, fromRepo].map((dir) => path.join(dir, "savannah"));
    differ += date(theirs, ours, files(ours), (name) => !same(path.join(theirs, name), path.join(ours, name)), files(theirs).filter((name) => !stat(path.join(ours, name))));
    fs.renameSync(work, target);
    return { differ, again: again.length };
  } catch (error) {
    fs.rmSync(work, { recursive: true, force: true });
    throw error;
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const done = seed(process.argv[2], process.argv[3]);
    if (done) console.log(`build/tree starts with what ${process.argv[2]} has compiled (${done.differ} files differ, ${done.again} parts are made again)`);
  } catch (error) {
    console.log(`build/tree starts empty: ${error.message}`);
  }
}
