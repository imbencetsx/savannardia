// ./savannah.sh try: opens the Windows or Linux build from GitHub in a tab on this Mac.
// The repo is public, so the address of the machine is locked with a key only this process has.
import { execFileSync } from "node:child_process";
import { constants, generateKeyPairSync, privateDecrypt, randomBytes } from "node:crypto";
import { mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

const run = (command, ...args) => execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
const has = (...args) => { try { run(...args); return true; } catch { return false; } };
const fail = (message) => { console.error(`savannah: ${message}`); process.exit(1); };

// This commit's build, or else the newest one of this branch, of what it was made from, or of main.
export function pick(artifacts, commit, branch, before = () => false) {
  const usable = artifacts.filter((a) => !a.expired && a.workflow_run.head_repository_id === a.workflow_run.repository_id)
    .sort((a, b) => b.created_at.localeCompare(a.created_at));
  const by = (test) => usable.find((a) => test(a.workflow_run));
  return by((r) => r.head_sha === commit) ?? by((r) => r.head_branch === branch) ?? by((r) => before(r.head_sha)) ?? by((r) => r.head_branch === "main");
}

export function lock() {
  const { publicKey, privateKey } = generateKeyPairSync("rsa", { modulusLength: 3072 });
  return {
    key: publicKey.export({ type: "spki", format: "der" }).toString("base64"),
    open: (text) => privateDecrypt({ key: privateKey, padding: constants.RSA_PKCS1_OAEP_PADDING, oaepHash: "sha256" }, Buffer.from(text, "base64")).toString(),
  };
}

async function main([platform, minutes = "30"]) {
  const repo = run("git", "remote", "get-url", "origin").replace(/^.*github\.com[:/]/, "").replace(/\.git$/, "");
  const api = (path) => JSON.parse(run("gh", "api", `repos/${repo}/${path}`));
  const tries = () => api("actions/workflows/savannah.yml/runs?event=workflow_dispatch&per_page=30").workflow_runs
    .filter((r) => r.display_title.startsWith("Try "));

  if (platform === "stop") {
    const open = tries().filter((r) => r.status !== "completed");
    for (const r of open) run("gh", "run", "cancel", String(r.id), "--repo", repo);
    console.log(open.length ? `closed: ${open.map((r) => r.display_title).join(", ")}` : "none is open");
    return;
  }
  if (!["windows", "linux"].includes(platform) || !/^\d+$/.test(minutes) || minutes < 5 || minutes > 120) {
    fail("./savannah.sh try windows|linux [MINUTES, 5 to 120], or ./savannah.sh try stop");
  }

  const branch = run("git", "rev-parse", "--abbrev-ref", "HEAD");
  const commit = run("git", "rev-parse", "HEAD");
  const build = pick(api(`actions/artifacts?name=tested-${platform}&per_page=100`).artifacts, commit, branch, (sha) => has("git", "merge-base", "--is-ancestor", sha, "HEAD"));
  if (!build) fail(`GitHub has no ${platform} build yet. Push this branch and wait for the Savannah workflow`);
  const from = build.workflow_run;
  if (from.head_sha !== commit) console.log(`This commit has no ${platform} build yet, so this is ${from.head_sha.slice(0, 10)} from ${from.head_branch}.`);
  if (run("git", "status", "--porcelain")) console.log("Your uncommitted changes aren't in it.");

  const { key, open } = lock();
  const id = randomBytes(5).toString("hex");
  const ref = has("git", "cat-file", "-e", `origin/${branch}:savannah/try/serve.mjs`) ? branch : "main";
  run("gh", "workflow", "run", "savannah.yml", "--repo", repo, "--ref", ref, "-f", `try=${platform}`, "-f", `build=${from.id}`, "-f", `minutes=${minutes}`, "-f", `key=${key}`, "-f", `id=${id}`);
  console.log(`Starting a ${platform} machine on GitHub. This takes a few minutes.`);

  const until = Date.now() + 20 * 60_000;
  let session;
  while (Date.now() < until) {
    await sleep(5000);
    session = tries().find((r) => r.display_title.includes(id));
    if (!session) continue;
    if (api(`actions/runs/${session.id}/artifacts`).artifacts.some((a) => a.name === "address")) break;
    if (session.status === "completed") fail(`it didn't start: ${session.html_url}`);
  }
  if (Date.now() >= until) fail(`it took too long. ./savannah.sh try stop, then again${session ? `: ${session.html_url}` : ""}`);

  const folder = mkdtempSync(join(tmpdir(), "savannah-try-"));
  let address;
  try {
    run("gh", "run", "download", String(session.id), "--repo", repo, "--name", "address", "--dir", folder);
    address = open(readFileSync(join(folder, "address"), "utf8"));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
  if (!/^https:\/\/[a-z0-9-]+\.trycloudflare\.com\/#[a-f0-9]{64}$/.test(address)) fail("the machine gave an address that isn't one");
  if (!process.env.SAVANNAH_TRY_NO_OPEN) run(process.platform === "darwin" ? "open" : "xdg-open", address);
  console.log(`\n${address}\n\nOpen for ${minutes} minutes, then deleted with all that's in it. Sooner: ./savannah.sh try stop
Anyone with this address can use that machine. Don't share it, and don't sign in to your own accounts there.`);
}

// Node names this file by its real place, also when it was started through a link.
if (import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  main(process.argv.slice(2)).catch((error) => fail(error.stderr?.toString().trim() || error.message));
}
