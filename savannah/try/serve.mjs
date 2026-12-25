// On the GitHub machine: puts its screen (VNC on 127.0.0.1:5900) behind a web address for ./savannah.sh try.
// The log of this run is public. Never print the address or the token.
import { spawn } from "node:child_process";
import { constants, createHash, publicEncrypt, randomBytes, timingSafeEqual } from "node:crypto";
import { createReadStream, existsSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { connect } from "node:net";
import { join, normalize, sep } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));

export const seal = (key, text) => publicEncrypt({
  key: Buffer.from(key, "base64"), format: "der", type: "spki", padding: constants.RSA_PKCS1_OAEP_PADDING, oaepHash: "sha256",
}, Buffer.from(text)).toString("base64");

const digest = (text) => createHash("sha256").update(text).digest();
export const same = (a, b) => timingSafeEqual(digest(a), digest(b));

// The page and noVNC are for anyone. The screen is only for who sends the token first.
export function gate({ modules, token, until, vnc = 5900 }) {
  const { WebSocketServer } = createRequire(join(modules, "x.js"))("ws");
  const viewer = join(modules, "node_modules/@novnc/novnc");
  const server = createServer((request, response) => {
    const path = request.url.split("?")[0];
    const send = (type, body) => { response.writeHead(200, { "content-type": type, "cache-control": "no-store", "referrer-policy": "no-referrer" }); response.end(body); };
    if (path === "/") return send("text/html; charset=utf-8", readFileSync(join(here, "page.html"), "utf8").replace("{{until}}", String(until)));
    const file = normalize(join(viewer, path));
    if (!/^\/(core|vendor)\/.*\.js$/.test(path) || !file.startsWith(viewer + sep) || !existsSync(file) || !statSync(file).isFile()) {
      response.writeHead(404);
      return response.end();
    }
    response.writeHead(200, { "content-type": "text/javascript", "cache-control": "max-age=3600" });
    createReadStream(file).pipe(response);
  });
  const sockets = new WebSocketServer({ server, path: "/screen", maxPayload: 16 << 20, handleProtocols: (offered) => (offered.has("binary") ? "binary" : false) });
  sockets.on("connection", (socket, request) => {
    const offered = new URL(request.url, "http://x").searchParams.get("token") ?? "";
    if (!same(offered, token)) return socket.close(4001, "wrong address");
    const screen = connect(vnc, "127.0.0.1");
    screen.on("data", (data) => { socket.send(data); if (socket.bufferedAmount > 8 << 20) { screen.pause(); drain(); } });
    const drain = () => setTimeout(() => (socket.bufferedAmount > 1 << 20 ? drain() : screen.resume()), 20);
    socket.on("message", (data) => screen.write(data));
    screen.on("close", () => socket.close());
    screen.on("error", () => socket.close());
    socket.on("close", () => screen.destroy());
    socket.on("error", () => screen.destroy());
  });
  return server;
}

async function serve({ TRY_WORK: work, TRY_KEY: key, TRY_MINUTES: minutes }) {
  const token = randomBytes(32).toString("hex");
  const server = gate({ modules: work, token, until: Date.now() + Math.min(120, Math.max(5, Number(minutes) || 30)) * 60_000 });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const tunnel = spawn(join(work, process.platform === "win32" ? "cloudflared.exe" : "cloudflared"),
    ["tunnel", "--no-autoupdate", "--url", `http://127.0.0.1:${server.address().port}`], { stdio: ["ignore", "ignore", "pipe"], windowsHide: true });
  tunnel.on("exit", () => process.exit(1));
  let said = "", address;
  tunnel.stderr.on("data", (data) => {
    if (address) return;
    said += data;
    if (/Registered tunnel connection/.test(said)) address = said.match(/https:\/\/[a-z0-9-]+\.trycloudflare\.com/)?.[0];
  });
  while (!address) await sleep(200);
  while (!(await fetch(address).then((r) => r.ok, () => false))) await sleep(2000);
  writeFileSync(join(work, "address.part"), seal(key, `${address}/#${token}`));
  renameSync(join(work, "address.part"), join(work, "address"));
}

// Leaves the server running for the steps after this one.
async function start({ TRY_WORK: work }) {
  rmSync(join(work, "address"), { force: true });
  const child = spawn(process.execPath, [fileURLToPath(import.meta.url), "serve"], { detached: true, stdio: "ignore", windowsHide: true });
  let ended = false;
  child.on("exit", () => (ended = true));
  for (let i = 0; i < 240 && !ended; i++) {
    if (existsSync(join(work, "address"))) { console.log("the screen is up"); process.exit(0); }
    await sleep(500);
  }
  console.error(ended ? "the web address closed again" : "no web address after two minutes");
  process.exit(1);
}

if (import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) await (process.argv[2] === "serve" ? serve : start)(process.env);
