import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { lock, pick } from "../try/open.mjs";
import { same, seal } from "../try/serve.mjs";

const artifact = (sha, branch, at, more = {}) => ({ created_at: at, expired: false, workflow_run: { head_sha: sha, head_branch: branch, repository_id: 1, head_repository_id: 1 }, ...more });

test("the address of a test machine opens only with the key that asked for it", () => {
  const mine = lock();
  const address = `https://a-long-name-made-of-several-random-words.trycloudflare.com/#${"a".repeat(64)}`;
  const sealed = seal(mine.key, address);
  assert.equal(mine.open(sealed), address);
  assert.throws(() => assert.equal(lock().open(sealed), address));
  assert.ok(same("token", "token"));
  for (const wrong of ["", "toke", "Token"]) assert.ok(!same(wrong, "token"));
});

test("a try uses this commit's build, then this branch's newest, then one it was made from, then main's", () => {
  const main = artifact("m", "main", "2026-01-09");
  const older = artifact("b1", "mine", "2026-01-02"), newer = artifact("b2", "mine", "2026-01-03");
  assert.equal(pick([main, older, newer], "b1", "mine"), older);
  assert.equal(pick([main, older, newer], "zz", "mine"), newer);
  assert.equal(pick([main, older], "zz", "other"), main);
  assert.equal(pick([main, older], "zz", "other", (sha) => sha === "b1"), older);
  assert.equal(pick([artifact("b1", "mine", "2026-01-02", { expired: true })], "b1", "mine"), undefined);
  const fork = artifact("b1", "mine", "2026-01-02");
  fork.workflow_run.head_repository_id = 2;
  assert.equal(pick([fork], "b1", "mine"), undefined);
});

test("it also starts from a folder that is reached through a link", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "savannah-link-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  symlinkSync(resolve("savannah/try"), join(dir, "try"));
  const { status, stderr } = spawnSync(process.execPath, [join(dir, "try/open.mjs"), "nowhere"], { encoding: "utf8" });
  assert.equal(status, 1);
  assert.match(stderr, /try windows\|linux/);
});
