// Drives the hosted (or a local) Web page through the ROM pick and "New game" and records what
// the page shows at each step: full-page screenshots, every console line and exception, every
// network request (so a 404, a CSP block or a new third-party request is visible), and the
// state of the page's controls (`#rom`, `#newgame`, `#status`). The ROM is chosen through the
// page's own <input type=file>: the browser reads it, nothing is uploaded or served.
//
// Needs Node 22+ (global WebSocket and fetch) and Edge or Chrome; no npm package.
//
//   node scripts/web-title-pass.mjs --rom path.nds --out build/evidence/j5-web-title/run1 \
//        [--url https://fablrc.github.io/dq9-rust/] [--query "mute=1"] [--debug-port 9333]
//
// Writes into --out: console.log, network.log, states.jsonl (control states with the wall
// time), shots/*.png, result.json.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const args = {};
for (let i = 2; i < process.argv.length; i++) {
  const arg = process.argv[i];
  if (!arg.startsWith("--")) continue;
  args[arg.slice(2)] = process.argv[i + 1]?.startsWith("--") ? "1" : (process.argv[++i] ?? "1");
}
const need = (key) => {
  if (!args[key]) throw new Error(`missing --${key}`);
  return args[key];
};
const rom = path.resolve(need("rom"));
const out = path.resolve(need("out"));
const page = new URL(args.url ?? "https://fablrc.github.io/dq9-rust/");
if (args.query) page.search = args.query;
const debugPort = Number(args["debug-port"] ?? 9333);
const browserPath = args.browser ?? [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
].find((p) => fs.existsSync(p));
if (!browserPath) throw new Error("no Chromium-based browser found (--browser)");

fs.mkdirSync(path.join(out, "shots"), { recursive: true });
const consoleLog = fs.createWriteStream(path.join(out, "console.log"));
const networkLog = fs.createWriteStream(path.join(out, "network.log"));
const stateLog = fs.createWriteStream(path.join(out, "states.jsonl"));
const started = Date.now();
const wall = () => ((Date.now() - started) / 1000).toFixed(1).padStart(7);
const say = (text) => console.log(`[${wall()}] ${text}`);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const profile = path.join(os.tmpdir(), `dq9-web-title-${debugPort}`);
try {
  fs.rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
} catch {}
const browser = spawn(
  browserPath,
  [
    `--remote-debugging-port=${debugPort}`,
    `--user-data-dir=${profile}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-timer-throttling",
    "--disable-renderer-backgrounding",
    "--disable-backgrounding-occluded-windows",
    "--window-size=1280,900",
    "about:blank",
  ],
  { stdio: "ignore" },
);
const stopBrowser = () => {
  try {
    browser.kill();
  } catch {}
};
process.on("exit", stopBrowser);

let version;
for (let i = 0; i < 100 && !version; i++) {
  try {
    version = await (await fetch(`http://127.0.0.1:${debugPort}/json/version`)).json();
  } catch {
    await sleep(200);
  }
}
if (!version) throw new Error("the browser did not open its DevTools port");
say(`browser ${version.Browser}`);
const target = await (await fetch(`http://127.0.0.1:${debugPort}/json/new?about:blank`, { method: "PUT" })).json();
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.onopen = resolve;
  socket.onerror = reject;
});
let nextId = 1;
const pending = new Map();
const listeners = [];
socket.onmessage = (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) {
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) reject(new Error(message.error.message));
    else resolve(message.result);
  } else if (message.method) {
    for (const listener of listeners) listener(message);
  }
};
const cdp = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });
const evaluate = async (expression) => {
  const result = await cdp("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.text + " " + (result.exceptionDetails.exception?.description ?? ""));
  }
  return result.result.value;
};

// ---- console, exceptions, network ----
let consoleErrors = 0;
let crashed = false;
const requests = new Map();
let badRequests = 0;
listeners.push((message) => {
  const { method, params } = message;
  if (method === "Runtime.consoleAPICalled") {
    const text = params.args.map((v) => v.value ?? v.description ?? "").join(" ");
    if (params.type === "error") consoleErrors++;
    consoleLog.write(`[${wall()}] ${params.type}: ${text}\n`);
  } else if (method === "Runtime.exceptionThrown") {
    consoleErrors++;
    const d = params.exceptionDetails;
    consoleLog.write(`[${wall()}] exception: ${d.text} ${d.exception?.description ?? ""}\n`);
  } else if (method === "Log.entryAdded") {
    const { level, text, url } = params.entry;
    if (level === "error") consoleErrors++;
    consoleLog.write(`[${wall()}] log.${level}: ${text} ${url ?? ""}\n`);
  } else if (method === "Inspector.targetCrashed") {
    crashed = true;
    say("the page crashed (Inspector.targetCrashed)");
  } else if (method === "Network.requestWillBeSent") {
    requests.set(params.requestId, { url: params.request.url, method: params.request.method });
    networkLog.write(`[${wall()}] request ${params.request.method} ${params.request.url}\n`);
  } else if (method === "Network.responseReceived") {
    const { status, url, mimeType } = params.response;
    if (status >= 400) badRequests++;
    networkLog.write(`[${wall()}] response ${status} ${mimeType} ${url}\n`);
  } else if (method === "Network.loadingFailed") {
    badRequests++;
    const url = requests.get(params.requestId)?.url ?? "?";
    networkLog.write(`[${wall()}] failed ${params.errorText}${params.blockedReason ? " " + params.blockedReason : ""} ${url}\n`);
  }
});
await cdp("Runtime.enable");
await cdp("Log.enable");
await cdp("Page.enable");
await cdp("DOM.enable");
await cdp("Network.enable");
await cdp("Network.setCacheDisabled", { cacheDisabled: true });
await cdp("Emulation.setDeviceMetricsOverride", { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });

// ---- helpers ----
const taken = [];
const shot = async (name) => {
  const png = await cdp("Page.captureScreenshot", { format: "png" });
  const file = `shots/${String(taken.length + 1).padStart(2, "0")}-${name}.png`;
  fs.writeFileSync(path.join(out, file), Buffer.from(png.data, "base64"));
  taken.push(file);
  say(`screenshot ${file}`);
};
const state = async (label) => {
  const s = JSON.parse(
    await evaluate(`(() => {
      const el = (id) => document.getElementById(id);
      const flag = (id) => (el(id) ? !!el(id).disabled : null);
      const c = el("dq9");
      return JSON.stringify({
        title: document.title,
        status: el("status")?.textContent ?? null,
        statusKind: el("status")?.dataset.kind ?? null,
        session: el("session")?.hidden === false ? el("session").textContent : null,
        disabled: { rom: flag("rom"), save: flag("save"), newgame: flag("newgame"), layout: flag("layout") },
        canvas: c ? { w: c.width, h: c.height, focused: document.activeElement === c } : null,
        // The Time selector and the phase its pushed mirror says the HUD draws (web.rs
        // show_time_of_day): the pass asserts they agree, on load and after a change.
        time: el("time") ? { value: el("time").value, text: el("time").selectedOptions[0]?.textContent ?? null } : null,
        hudTime: c?.dataset.time ?? null,
        gpu: !!navigator.gpu,
      });
    })()`),
  );
  const line = { wall: Number(wall()), label, ...s };
  stateLog.write(JSON.stringify(line) + "\n");
  say(`${label}: status="${s.status}" kind=${s.statusKind} disabled=${JSON.stringify(s.disabled)}`);
  return s;
};
const centre = async (selector) =>
  JSON.parse(
    await evaluate(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
      return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 }); })()`),
  );
const click = async (selector) => {
  const { x, y } = await centre(selector);
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  await cdp("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
  await cdp("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
};
const tap = async (key, code, vk) => {
  const base = { key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
  await cdp("Input.dispatchKeyEvent", { type: "keyDown", ...base });
  await sleep(60);
  await cdp("Input.dispatchKeyEvent", { type: "keyUp", ...base });
};

// ---- the pass ----
say(`open ${page}`);
await cdp("Page.navigate", { url: page.toString() });
let ready = false;
for (let i = 0; i < 240 && !ready; i++) {
  ready = await evaluate("(() => { const r = document.getElementById('rom'); return !!r && !r.disabled; })()").catch(() => false);
  if (!ready) await sleep(250);
}
if (!ready) throw new Error("the page never enabled the ROM field");
await sleep(500);
const gpu = await evaluate(
  `(async () => { if (!navigator.gpu) return "no navigator.gpu";
    const a = await navigator.gpu.requestAdapter(); return a ? "webgpu adapter ok" : "navigator.gpu present, no adapter"; })()`,
).catch((e) => `gpu probe failed: ${e.message}`);
say(`graphics: ${gpu}`);
const before = await state("loaded, no ROM");
await shot("loaded-no-rom");

// A click on the disabled button must do nothing.
await click("#newgame");
await sleep(500);
await state("after clicking New game with no ROM");

const doc = await cdp("DOM.getDocument", { depth: 0 });
const input = await cdp("DOM.querySelector", { nodeId: doc.root.nodeId, selector: "#rom" });
say(`choose ROM ${path.basename(rom)} (read by the browser, not served)`);
await cdp("DOM.setFileInputFiles", { files: [rom], nodeId: input.nodeId });
let sawDisabled = false;
let newGameEnabledAt = null;
for (let i = 0; i < 600 && newGameEnabledAt === null; i++) {
  const s = JSON.parse(
    await evaluate(`JSON.stringify({ rom: document.getElementById('rom').disabled, ng: document.getElementById('newgame').disabled })`),
  );
  if (s.rom) sawDisabled = true;
  if (!s.ng) newGameEnabledAt = Number(wall());
  else await sleep(100);
}
const afterRom = await state("ROM chosen (New game enabled or timeout)");
await sleep(1500);
await shot("rom-read-before-new-game");
const settled = await state("ROM read, 1.5 s later");
// The Time selector is the page's input; the HUD draws the game's own phase, which entry
// clock commands may have moved. The pass changes the selector with a real key on the
// control, lets the map reload, and compares the two again (`time`/`hudTime` in `state`).
await evaluate("document.getElementById('time').focus()");
await tap("ArrowDown", "ArrowDown", 40);
await sleep(2500);
const changed = await state("after one Time change");
// The HUD's label is capitalised ("Day") and the option's text is not ("day").
const agrees = (s) =>
  s.time !== null && s.hudTime !== null && s.time.text.toLowerCase() === s.hudTime.toLowerCase();
const loadAgrees = agrees(settled);
const changeAgrees = agrees(changed);
say(`Time select/HUD: load select=${settled.time?.text} hud=${settled.hudTime} (${loadAgrees}); `
  + `after change select=${changed.time?.text} hud=${changed.hudTime} (${changeAgrees})`);

if (newGameEnabledAt !== null) {
  await click("#newgame");
  say("clicked New game");
  for (const [label, wait] of [["+1 s", 1000], ["+3 s", 2000], ["+6 s", 3000], ["+12 s", 6000]]) {
    await sleep(wait);
    await state(`after New game ${label}`);
    await shot(`new-game-${label.replace(/[^0-9]/g, "")}s`);
  }
  // Advance the first messages with real key events on the canvas, then the first field frame.
  await evaluate("document.getElementById('dq9').focus()");
  for (let round = 1; round <= (Number(args.rounds ?? 6)); round++) {
    for (let k = 0; k < 8; k++) {
      await tap("Enter", "Enter", 13);
      await sleep(400);
    }
    await state(`after ${round * 8} Enter presses`);
    await shot(`enter-${String(round * 8).padStart(2, "0")}`);
  }
}

const summary = {
  ok: !crashed && newGameEnabledAt !== null && loadAgrees && changeAgrees,
  url: page.toString(),
  browser: version.Browser,
  graphics: gpu,
  newGameDisabledBeforeRom: before.disabled.newgame,
  romFieldDisabledWhileReading: sawDisabled,
  newGameEnabledAtWall: newGameEnabledAt,
  statusAfterRom: afterRom.status,
  timeSelectOnLoad: settled.time?.text ?? null,
  hudTimeOnLoad: settled.hudTime,
  timeSelectAfterChange: changed.time?.text ?? null,
  hudTimeAfterChange: changed.hudTime,
  timeAgreesOnLoad: loadAgrees,
  timeAgreesAfterChange: changeAgrees,
  consoleErrors,
  badRequests,
  requests: [...requests.values()].length,
  shots: taken,
  wallSeconds: (Date.now() - started) / 1000,
};
fs.writeFileSync(path.join(out, "result.json"), JSON.stringify(summary, null, 2));
say(`result: ${JSON.stringify({ ok: summary.ok, consoleErrors, badRequests })}`);
for (const s of [consoleLog, networkLog, stateLog]) await new Promise((resolve) => s.end(resolve));
stopBrowser();
process.exit(summary.ok ? 0 : 1);
