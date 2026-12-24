import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

test("the release manifest rejects missing, altered and mismatched candidates", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "savannah-release-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const run = (...args) => spawnSync("python3", ["savannah/release/verify.py", dir, ...args], { encoding: "utf8" });
  const put = (name, value) => writeFileSync(join(dir, name), value);
  const names = ["savannardia-linux-x64.tar.gz", "savannardia-windows-x64.exe"];
  put(names[0], "linux");
  assert.notEqual(run("--record").status, 0);
  put(names[1], "windows");
  const recorded = run("--record");
  assert.equal(recorded.status, 0, recorded.stderr);
  assert.equal(run().status, 0);
  for (const [i, name] of names.entries()) {
    put(name, "changed");
    assert.notEqual(run().status, 0);
    put(name, i ? "windows" : "linux");
  }
  for (const field of ["commit", "version"]) {
    put("SHA256.json", JSON.stringify({ ...JSON.parse(recorded.stdout), [field]: "wrong" }));
    assert.notEqual(run().status, 0);
  }
});
