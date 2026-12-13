// Keyboard and accessibility-tree audit of the Web page (crates/dq9-app/web/index.html).
//
// Serves a web directory (default: crates/dq9-app/web, which needs a built pkg/, see
// docs/app/browser.md) on 127.0.0.1, opens it in Edge or Chrome over the DevTools protocol and
// records, with real key events only (Input.dispatchKeyEvent, no script focus calls):
//   - ax-tree.json / ax-outline.txt: Chromium's accessibility tree (Accessibility.getFullAXTree),
//     the data a screen reader consumes, plus a "what a screen reader announces" line per node
//     (an emulation: role + name + state composed from the AX tree, no NVDA/JAWS here);
//   - focus-order.json / focus-order.txt: every Tab stop, with its role, accessible name, whether
//     the focus is visible (:focus-visible, outline) and a screenshot per stop (shots/);
//   - activation.json: Enter/Space/arrow on each control, with where the focus went and what
//     the live region received;
//   - live-region.json: every mutation of #status over the session, every text written into the
//     hidden live regions (#announcer/#alerter, written by web.rs through `window.dq9Announce`,
//     and #recording-state, the recording indicator's single state message) and the network
//     requests (the page must make none beyond its own origin).
// With --rom the ROM is chosen through the page's own <input type=file> (read by the browser,
// not uploaded) so the controls that wait for it, the live announcements and the game's focus
// capture can be audited too.
//
// Needs Node 22+ (global WebSocket and fetch) and Edge or Chrome; no npm package.
//
//   node scripts/web-accessibility.mjs --out build/evidence/web-accessibility/after \
//        [--rom path.nds] [--web crates/dq9-app/web] [--url http://...] [--debug-port 9334]
//
// Exit code 1 when a check fails (the failures are listed in result.json and on the console).

import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

const args = {};
for (let i = 2; i < process.argv.length; i++) {
  const arg = process.argv[i];
  if (!arg.startsWith("--")) continue;
  args[arg.slice(2)] = process.argv[i + 1]?.startsWith("--") ? "1" : (process.argv[++i] ?? "1");
}
if (!args.out) throw new Error("missing --out");
const out = path.resolve(args.out);
const rom = args.rom ? path.resolve(args.rom) : null;
const webDir = path.resolve(args.web ?? "crates/dq9-app/web");
const debugPort = Number(args["debug-port"] ?? 9334);
const browserPath = args.browser ?? [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
].find((p) => fs.existsSync(p));
if (!browserPath) throw new Error("no Chromium-based browser found (--browser)");

fs.mkdirSync(path.join(out, "shots"), { recursive: true });
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const started = Date.now();
const say = (text) => console.log(`[${((Date.now() - started) / 1000).toFixed(1).padStart(6)}] ${text}`);
const failures = [];
const check = (ok, text) => {
  say(`${ok ? "ok  " : "FAIL"} ${text}`);
  if (!ok) failures.push(text);
};

// ---- static server for the web directory ----
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".svg": "image/svg+xml" };
let pageUrl = args.url;
let server = null;
if (!pageUrl) {
  server = http.createServer((req, res) => {
    const name = decodeURIComponent(new URL(req.url, "http://x").pathname);
    const file = path.join(webDir, name === "/" ? "index.html" : name);
    if (!file.startsWith(webDir) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" });
    fs.createReadStream(file).pipe(res);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  pageUrl = `http://127.0.0.1:${server.address().port}/`;
}
if (args.query) pageUrl += (pageUrl.includes("?") ? "&" : "?") + args.query;

// ---- the browser ----
const profile = path.join(os.tmpdir(), `dq9-web-a11y-${debugPort}`);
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
const stop = () => {
  try {
    browser.kill();
  } catch {}
  server?.close();
};
process.on("exit", stop);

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

const origin = new URL(pageUrl).origin;
const requests = [];
const consoleErrors = [];
listeners.push((m) => {
  if (m.method === "Network.requestWillBeSent") requests.push(m.params.request.url);
  if (m.method === "Runtime.exceptionThrown") consoleErrors.push(m.params.exceptionDetails.text);
  if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") {
    consoleErrors.push(m.params.args.map((a) => a.value ?? a.description).join(" "));
  }
});
await cdp("Runtime.enable");
await cdp("Page.enable");
await cdp("DOM.enable");
await cdp("Network.enable");
await cdp("Accessibility.enable");
await cdp("Network.setCacheDisabled", { cacheDisabled: true });
await cdp("Emulation.setDeviceMetricsOverride", { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
// The tab must behave as the focused one, or key events never reach the page.
await cdp("Page.bringToFront");
await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });

// ---- helpers ----
const writeJson = (name, value) => fs.writeFileSync(path.join(out, name), JSON.stringify(value, null, 2));
let shotNumber = 0;
const shot = async (label) => {
  const { data } = await cdp("Page.captureScreenshot", { format: "png" });
  const name = `${String(++shotNumber).padStart(2, "0")}-${label}.png`;
  fs.writeFileSync(path.join(out, "shots", name), Buffer.from(data, "base64"));
  return name;
};

const key = async (name, { shift = false } = {}) => {
  const table = {
    Tab: { code: "Tab", vk: 9 },
    Enter: { code: "Enter", vk: 13, text: "\r" },
    " ": { code: "Space", vk: 32, text: " " },
    ArrowDown: { code: "ArrowDown", vk: 40 },
    ArrowUp: { code: "ArrowUp", vk: 38 },
  }[name];
  const base = { key: name, code: table.code, windowsVirtualKeyCode: table.vk, modifiers: shift ? 8 : 0 };
  await cdp("Input.dispatchKeyEvent", { type: table.text ? "keyDown" : "rawKeyDown", ...base, text: table.text });
  await cdp("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  await sleep(120);
};

// What the page's focus is on, with its accessible name from the AX tree.
const AX_PROPS = ["live", "atomic", "relevant", "busy", "disabled", "focusable", "focused", "checked",
  "expanded", "invalid", "readonly", "required", "hidden", "hiddenRoot", "settable", "roledescription"];
const axNodes = async () => (await cdp("Accessibility.getFullAXTree")).nodes;
const simplify = (n) => ({
  id: n.nodeId,
  parent: n.parentId ?? null,
  children: n.childIds ?? [],
  backendDOMNodeId: n.backendDOMNodeId ?? null,
  ignored: !!n.ignored,
  ignoredReasons: n.ignored ? (n.ignoredReasons ?? []).map((r) => r.name) : undefined,
  role: n.role?.value ?? null,
  name: n.name?.value ?? "",
  nameSources: (n.name?.sources ?? []).filter((s) => s.value || s.attribute).map((s) => s.type + (s.attribute ? `:${s.attribute}` : "")),
  description: n.description?.value ?? "",
  value: n.value?.value,
  properties: Object.fromEntries((n.properties ?? []).filter((p) => AX_PROPS.includes(p.name)).map((p) => [p.name, p.value?.value])),
});
const focusInfo = async () => {
  const info = JSON.parse(
    await evaluate(`(() => {
      const el = document.activeElement;
      if (!el || el === document.body || el === document.documentElement) return JSON.stringify({ tag: "body" });
      const cs = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return JSON.stringify({
        tag: el.tagName.toLowerCase(), id: el.id || null, fx: el.dataset.fx || null, type: el.type || null,
        text: (el.textContent || "").trim().slice(0, 60),
        focusVisible: el.matches(":focus-visible"),
        outline: cs.outlineStyle + " " + cs.outlineWidth + " " + cs.outlineColor,
        rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
        disabled: !!el.disabled,
      });
    })()`),
  );
  if (info.tag === "body") return info;
  const { result } = await cdp("Runtime.evaluate", { expression: "document.activeElement" });
  const node = await cdp("DOM.describeNode", { objectId: result.objectId });
  const ax = (await axNodes()).map(simplify).find((n) => n.backendDOMNodeId === node.node.backendNodeId);
  info.ax = ax && { role: ax.role, name: ax.name, description: ax.description, value: ax.value, properties: ax.properties };
  return info;
};

// What a screen reader says for one AX node: name, role, then states (an emulation, see header).
const hear = (n) => {
  const p = n.properties;
  const states = [];
  if (p.disabled) states.push("unavailable");
  if (p.checked === "true") states.push("checked");
  else if (p.checked === "false") states.push("not checked");
  if (p.expanded === "true") states.push("expanded");
  else if (p.expanded === "false") states.push("collapsed");
  if (p.live) states.push(`live region ${p.live}`);
  const label = { status: "status", combobox: "combo box", button: "button", checkbox: "check box",
    group: "group", application: "application", banner: "banner", main: "main landmark", DisclosureTriangle: "disclosure" }[n.role] ?? n.role;
  const value = n.value !== undefined && n.value !== "" ? `, ${n.value}` : "";
  return [n.name || "(no name)", label, ...states].join(", ") + value;
};
const outline = (nodes) => {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const lines = [];
  const walk = (n, depth) => {
    if (!n.ignored && !["none", "generic", "InlineTextBox", "LineBreak"].includes(n.role)) {
      const extra = Object.entries(n.properties).filter(([, v]) => v !== undefined && v !== false).map(([k, v]) => (v === true ? k : `${k}=${v}`));
      lines.push(`${"  ".repeat(depth)}${n.role} ${JSON.stringify(n.name)}${n.value !== undefined ? ` value=${JSON.stringify(n.value)}` : ""}${extra.length ? ` {${extra.join(", ")}}` : ""}\n${"  ".repeat(depth)}  -> hears: ${hear(n)}`);
      depth++;
    }
    for (const id of n.children) if (byId.has(id)) walk(byId.get(id), depth);
  };
  walk(nodes[0], 0);
  return lines.join("\n") + "\n";
};
const captureAx = async (label) => {
  const nodes = (await axNodes()).map(simplify);
  writeJson(`ax-tree-${label}.json`, nodes.filter((n) => !n.ignored));
  fs.writeFileSync(path.join(out, `ax-outline-${label}.txt`), outline(nodes));
  return nodes;
};

// Puts the focus and the sequential-navigation starting point back at the top of the document.
const startFromTop = () =>
  evaluate(`(() => {
    document.activeElement?.blur();
    window.scrollTo(0, 0);
    const range = document.createRange();
    range.setStart(document.body, 0);
    range.collapse(true);
    const selection = getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    return true;
  })()`);

// Tab from the document start until the focus leaves the page or wraps.
const tabOrder = async (label) => {
  await startFromTop();
  const stops = [];
  for (let i = 0; i < 40; i++) {
    await key("Tab");
    const info = await focusInfo();
    if (info.tag === "body" && stops.length === 0 && i < 2) continue; // the first Tab may only enter the page
    if (info.tag === "body") {
      stops.push({ n: i + 1, left: "focus left the page (browser UI) or reached the end" });
      break;
    }
    info.n = i + 1;
    info.shot = await shot(`${label}-tab${String(i + 1).padStart(2, "0")}-${info.id ?? info.fx ?? info.tag}`);
    stops.push(info);
    info.key = info.id ?? info.fx ?? info.tag;
    if (stops.length > 1 && stops.at(-2).key === info.key) {
      stops.pop();
      stops.push({ n: i + 1, left: `KEYBOARD TRAP: Tab does not leave ${info.key} (focus did not move)` });
      break;
    }
    if (stops.length > 1 && stops[0].key === info.key) {
      stops.push({ n: i + 2, left: "wrapped to the first stop" });
      break;
    }
  }
  writeJson(`focus-order-${label}.json`, stops);
  const text = stops
    .map((s) => (s.left ? `${s.n}. -- ${s.left}` :
      `${s.n}. ${s.tag}${s.id ? "#" + s.id : ""}${s.fx ? `[data-fx=${s.fx}]` : ""}${s.type ? `[${s.type}]` : ""} | hears: ${s.ax ? hear({ ...s.ax, value: s.ax.value }) : "?"} | focus-visible=${s.focusVisible} outline="${s.outline}"`))
    .join("\n");
  fs.writeFileSync(path.join(out, `focus-order-${label}.txt`), text + "\n");
  say(`focus order (${label}):\n${text}`);
  return stops;
};

// ---- the audit ----
say(`open ${pageUrl}`);
await cdp("Page.addScriptToEvaluateOnNewDocument", {
  source: `
    window.__status = [];
    window.__live = [];
    window.__tabDefaultPrevented = [];
    addEventListener("keydown", (e) => { if (e.key === "Tab") window.__tabDefaultPrevented.push(e.defaultPrevented); });
    document.addEventListener("DOMContentLoaded", () => {
      const el = document.querySelector("#status");
      window.__status.push({ t: Math.round(performance.now()), text: el.textContent, kind: el.dataset.kind });
      new MutationObserver(() => window.__status.push({ t: Math.round(performance.now()), text: el.textContent, kind: el.dataset.kind }))
        .observe(el, { childList: true, characterData: true, subtree: true, attributes: true, attributeFilter: ["data-kind"] });
      // Every live region (role=status/alert, aria-live): a non-empty text appearing in one is
      // what a screen reader announces.
      for (const live of document.querySelectorAll("[role=status], [role=alert], [aria-live]")) {
        new MutationObserver(() => {
          if (live.textContent.trim()) window.__live.push({ t: Math.round(performance.now()), region: live.id, text: live.textContent.trim() });
        }).observe(live, { childList: true, characterData: true, subtree: true });
      }
    });`,
});
await cdp("Page.navigate", { url: pageUrl });
for (let i = 0; i < 300; i++) {
  if (await evaluate(`!!document.querySelector("#rom") && !document.querySelector("#rom").disabled`).catch(() => false)) break;
  await sleep(200);
}
const engineUp = await evaluate(`!document.querySelector("#rom").disabled`);
check(engineUp, "the engine initialised and enabled the ROM field");
await sleep(500);
await shot("loaded");

// 1. static facts about the labelled controls.
const ax0 = await captureAx("loaded");
const named = (role, re) => ax0.find((n) => !n.ignored && n.role === role && re.test(n.name));
check(!!named("button", /^New game$/), "AX: button named \"New game\"");
check(!!named("button", /Save recording/), "AX: button named \"Save recording\"");
check(ax0.some((n) => !n.ignored && n.role === "status"), "AX: a status role is exposed");
const statusNode = ax0.find((n) => !n.ignored && n.role === "status");
check(statusNode?.properties.live === "polite", "AX: the status live region is polite");
const canvasNode = ax0.find((n) => !n.ignored && n.backendDOMNodeId !== null && n.properties.focusable && /canvas|application|Canvas/.test(n.role ?? ""));
check(!!canvasNode?.name, `AX: the canvas has an accessible name (${JSON.stringify(canvasNode?.name)}, role ${canvasNode?.role})`);
const canvasDescription = canvasNode?.description ?? "";
check(/Arrow keys walk/.test(canvasDescription), `AX: the canvas description carries the keys (${JSON.stringify(canvasDescription.slice(0, 50))})`);
check(/Game view:/.test(canvasDescription), `AX: the canvas description carries the game view's text status (${JSON.stringify(canvasDescription.slice(-50))})`);
check(await evaluate(`document.querySelector("#recording").getAttribute("aria-hidden") === "true"`), "the recording indicator is aria-hidden (a glyph stream, not a message)");
for (const [id, expectName] of [["time", /^Time/], ["layout", /^Screens/], ["screens", /^Field/]]) {
  const node = ax0.find((n) => !n.ignored && n.role === "combobox" && expectName.test(n.name));
  check(!!node, `AX: select #${id} has a name containing its visible label (${JSON.stringify(node?.name)})`);
}
const unnamed = ax0.filter((n) => !n.ignored && n.properties.focusable && !n.name && !["generic", "none"].includes(n.role));
check(unnamed.length === 0, `AX: every focusable node has a name (${unnamed.map((n) => n.role).join(", ") || "none unnamed"})`);
const decorative = await evaluate(`[...document.querySelectorAll("header *")].filter((e) => getComputedStyle(e).display === "none").length`);
say(`display:none nodes in the header: ${decorative}`);

// 2. keyboard-only: the Tab order before the ROM (New game disabled).
const orderNoRom = await tabOrder("norom");
const tabIds = orderNoRom.filter((s) => !s.left).map((s) => s.key);
check(!tabIds.includes("newgame"), "disabled New game is skipped by Tab before the ROM");
check(tabIds.at(-1) === "dq9" && !/TRAP/.test(orderNoRom.at(-1)?.left ?? ""), "Tab reaches the canvas last and then leaves it (no keyboard trap)");
const canvasStop = orderNoRom.find((s) => s.id === "dq9");
check(!!canvasStop?.focusVisible && !/^none/.test(canvasStop?.outline ?? "none"), `the canvas shows a focus indicator when focused by the keyboard (${canvasStop?.outline})`);
for (const s of orderNoRom.filter((s) => s.key && s.key !== "dq9" && !s.left)) {
  check(!!s.focusVisible && !/^none/.test(s.outline), `focus visible on ${s.key} (${s.outline})`);
}

// 2b. the recording indicator: web.rs writes #recording once a second, glyphs and step count
// included. Feed it the same texts the engine writes and check that only a state change is
// spoken, once, and that no glyph or count reaches the accessibility tree.
const indicator = (text, hidden) =>
  `(() => { const el = document.querySelector("#recording"); el.textContent = ${JSON.stringify(text)}; el.hidden = ${hidden}; return true; })()`;
const liveSince = async (mark) => evaluate(`window.__live.slice(${mark})`);
let mark = await evaluate(`window.__live.length`);
for (const steps of [10, 11, 12, 13, 14]) {
  await evaluate(indicator(`● recording · seed 7 · ${steps} steps`, false));
  await sleep(80);
}
const stateMessages = (await liveSince(mark)).filter((m) => m.region === "recording-state");
check(stateMessages.length === 1, `the recording indicator's five step ticks are one announcement (${stateMessages.length}: ${stateMessages.map((m) => m.text).join(" | ")})`);
check(stateMessages.length === 1 && !/\d/.test(stateMessages[0].text), `the recording state names no step count (${JSON.stringify(stateMessages[0]?.text)})`);
const axRecording = await captureAx("recording");
check(!axRecording.some((n) => !n.ignored && /[\u25cf\u25b6]|\d+ steps/.test(n.name)), "AX: no glyph or step count of the recording indicator is exposed");
check(axRecording.some((n) => !n.ignored && /Recording this session/.test(n.name)), "AX: the recording state is reachable in the accessibility tree");
mark = await evaluate(`window.__live.length`);
for (const steps of [900, 901]) {
  await evaluate(indicator(`▶ replay · seed 7 · ${steps} steps`, false));
  await sleep(80);
}
const replayMessages = (await liveSince(mark)).filter((m) => m.region === "recording-state");
check(replayMessages.length === 1 && /Replaying/.test(replayMessages[0].text), `a replay is announced once, as a state (${JSON.stringify(replayMessages.map((m) => m.text))})`);
await evaluate(indicator("", true));
check((await evaluate(`document.querySelector("#recording-state")?.textContent ?? ""`)) === "", "the recording state clears when no recording runs");

// 3. with a ROM: the controls that wait for it, the announcements and the game's focus capture.
const result = { browser: version.Browser, url: pageUrl, rom: rom ? path.basename(rom) : null };
if (rom) {
  const doc = await cdp("DOM.getDocument", { depth: 0 });
  const input = await cdp("DOM.querySelector", { nodeId: doc.root.nodeId, selector: "#rom" });
  say("choose the ROM through the page's file input (read by the browser, not served)");
  await cdp("DOM.setFileInputFiles", { files: [rom], nodeId: input.nodeId });
  for (let i = 0; i < 600; i++) {
    if (await evaluate(`!document.querySelector("#newgame").disabled`)) break;
    await sleep(200);
  }
  check(await evaluate(`!document.querySelector("#newgame").disabled`), "New game enabled once the ROM is read");
  await sleep(1500);
  result.focusAfterRom = await focusInfo();
  say(`focus after the ROM is read: ${JSON.stringify({ tag: result.focusAfterRom.tag, id: result.focusAfterRom.id })}`);
  await shot("rom-read");
  await captureAx("rom-read");
  const order = await tabOrder("rom");
  const ids = order.filter((s) => !s.left).map((s) => s.key);
  check(ids.includes("newgame"), "New game is in the Tab order once the ROM is read");
  check(ids.indexOf("newgame") < ids.indexOf("dq9"), "New game comes before the canvas");
  const expected = ["summary", "rom", "save", "recordfile", "time", "layout", "fxaa", "contact-shadows", "bloom", "tonemapping", "grading", "vignette", "dithering", "edge-accent", "glass", "screens", "newgame", "dq9"];
  check(JSON.stringify(ids.slice(0, expected.length)) === JSON.stringify(expected), `Tab order is the visual order: ${ids.join(" > ")}`);
  check(await evaluate(`window.__live.some((l) => l.region === "announcer" && /ROM read locally/.test(l.text))`), "the ROM read is announced through #announcer");
  check(await evaluate(`typeof window.dq9Announce === "function"`), "the page exposes the dq9Announce hook web.rs calls");
  check(await evaluate(`!Object.getOwnPropertyDescriptor(document.querySelector("#status"), "textContent")`), "the page no longer hooks #status textContent to guess what to announce");

  // Keyboard activation of the selects and checkboxes: does the focus stay on the control?
  const probes = [];
  const probe = async (label, id, keyName, tabs) => {
    await startFromTop();
    // Tab until the control has the focus.
    for (let i = 0; i < 40; i++) {
      await key("Tab");
      if ((await evaluate(`document.activeElement?.id || document.activeElement?.dataset?.fx || ""`)) === id) break;
    }
    const before = await focusInfo();
    const statusBefore = await evaluate(`document.querySelector("#status").textContent`);
    const valueBefore = await evaluate(`(() => { const e = document.activeElement; return e.type === "checkbox" ? e.checked : e.value; })()`);
    await key(keyName);
    await sleep(400);
    const after = await focusInfo();
    const valueAfter = await evaluate(`(() => { const e = [...document.querySelectorAll("#${id}, [data-fx='${id}']")][0]; return e.type === "checkbox" ? e.checked : e.value; })()`);
    const statusAfter = await evaluate(`document.querySelector("#status").textContent`);
    // The phase the HUD draws (#dq9[data-time], written by web.rs show_time_of_day): the Time
    // selector mirrors it, so the option this phase names is the one a refused change returns to.
    const hudPhase = await evaluate(`(() => {
      const select = document.querySelector("#time");
      const hud = document.querySelector("#dq9")?.dataset?.time;
      if (!select || !hud) return null;
      return [...select.options].find((o) => o.textContent.trim().toLowerCase() === hud.toLowerCase())?.value ?? null;
    })()`);
    const entry = {
      label, id, key: keyName,
      focusBefore: before.id ?? before.fx ?? before.tag, focusAfter: after.id ?? after.fx ?? after.tag,
      valueBefore, valueAfter, changed: valueBefore !== valueAfter, hudPhase,
      statusBefore, statusAfter, shot: await shot(`${label}`),
    };
    // A map's entry clock commands can pin the phase (App::apply_event_lighting) and
    // App::sync_time_select then puts the selector back on it: the selection is refused, not
    // swallowed, so the check is that the key either moved the value or the game's own phase
    // came back.
    entry.refused = !entry.changed && id === "time" && hudPhase !== null && valueAfter === hudPhase;
    probes.push(entry);
    check(entry.changed || entry.refused, `${label}: the key changed the value (${valueBefore} -> ${valueAfter})${entry.refused ? ` or the game refused it back to the HUD's phase (${hudPhase})` : ""}`);
    check(entry.focusAfter === id, `${label}: the focus stays on the control after the change (now ${entry.focusAfter})`);
    return entry;
  };
  await probe("layout-arrow-down", "layout", "ArrowDown");
  await probe("time-arrow-down", "time", "ArrowDown");
  await probe("fxaa-space", "fxaa", " ");
  await probe("bloom-space", "bloom", " ");
  await probe("screens-arrow-down", "screens", "ArrowDown");

  // New game by keyboard: Enter on the focused button; the page then gives the focus to the game.
  await startFromTop();
  for (let i = 0; i < 40; i++) {
    await key("Tab");
    if ((await evaluate(`document.activeElement?.id`)) === "newgame") break;
  }
  const mark = await evaluate(`window.__status.length`);
  await key("Enter");
  await sleep(1500);
  const afterNewGame = await focusInfo();
  probes.push({ label: "newgame-enter", focusAfter: afterNewGame.id ?? afterNewGame.tag, status: await evaluate(`document.querySelector("#status").textContent`) });
  check(await evaluate(`window.__live.some((l) => l.region === "announcer" && /New game/.test(l.text))`), "New game by Enter is announced through #announcer");
  await shot("after-new-game");

  // The canvas has the keyboard: Tab and Shift+Tab must still leave it.
  const onCanvas = (await evaluate(`document.activeElement?.id`)) === "dq9";
  say(`the canvas holds the focus after New game: ${onCanvas}`);
  if (onCanvas) {
    await evaluate(`window.__tabDefaultPrevented.length = 0`);
    await key("Tab", { shift: true });
    const left = await focusInfo();
    const prevented = await evaluate(`window.__tabDefaultPrevented.slice()`);
    check(left.id !== "dq9" && left.tag !== "body", `Shift+Tab leaves the canvas for #${left.id} (Tab default prevented: ${JSON.stringify(prevented)})`);
    probes.push({ label: "canvas-shift-tab", focusAfter: left.id ?? left.tag, tabDefaultPrevented: prevented });
  }

  // How often does the live region change while the game runs? (every change is a polite
  // announcement for a screen reader)
  await evaluate(`document.querySelector("#dq9").focus()`);
  const t0 = await evaluate(`performance.now()`);
  const n0 = await evaluate(`window.__status.length`);
  const l0 = await evaluate(`window.__live.length`);
  for (let i = 0; i < 24; i++) {
    await key("Enter");
    await sleep(250);
  }
  const t1 = await evaluate(`performance.now()`);
  const entries = await evaluate(`window.__status.slice(${n0})`);
  result.liveDuringPlay = { seconds: +((t1 - t0) / 1000).toFixed(1), mutations: entries.length, lines: entries.map((e) => e.text).slice(0, 40) };
  const announced = await evaluate(`window.__live.slice(${l0})`);
  result.liveDuringPlay.announcements = announced;
  say(`#status text changes while the prologue runs: ${entries.length}; live-region announcements: ${announced.length} in ${result.liveDuringPlay.seconds} s`);
  check(announced.length === 0, `engine status lines are not announced while playing (${announced.map((a) => a.text).slice(0, 3).join(" | ")})`);

  // The error path: a file that is not the game reaches #alerter through the same hook, in
  // web.rs's own words (no sentence the page has to know), in the error style and in #status.
  for (let i = 0; i < 100; i++) {
    if (!(await evaluate(`document.querySelector("#rom").disabled`))) break;
    await sleep(100);
  }
  const junk = path.join(out, "not-a-dq9-rom.nds");
  fs.writeFileSync(junk, "this is not a Dragon Quest IX ROM\n");
  const docRead = await cdp("DOM.getDocument", { depth: 0 });
  const romAgain = await cdp("DOM.querySelector", { nodeId: docRead.root.nodeId, selector: "#rom" });
  await cdp("DOM.setFileInputFiles", { files: [junk], nodeId: romAgain.nodeId });
  let alert = null;
  for (let i = 0; i < 100 && !alert; i++) {
    alert = (await evaluate(`window.__live.find((l) => l.region === "alerter") ?? null`));
    await sleep(100);
  }
  const shownError = await evaluate(`({ text: document.querySelector("#status").textContent, kind: document.querySelector("#status").dataset.kind })`);
  result.errorNotice = { alert, shownError, shot: await shot("not-a-rom") };
  check(!!alert && /not a European Dragon Quest IX ROM/.test(alert.text), `an error reaches #alerter (${JSON.stringify(alert?.text)})`);
  check(!!alert && shownError.kind === "error" && shownError.text === alert.text, `the visible status line shows the same error in the error style (${JSON.stringify(shownError.text)})`);
  writeJson("activation.json", probes);
}
writeJson("live-region.json", { statusText: await evaluate(`window.__status`), announced: await evaluate(`window.__live`) });

if (rom) {
  // The engine's own progress lines reach #status (visible) but must not be read aloud.
  const engineLine = /^(music: |event \d+ queued|sound effect |battle: |map screen )/;
  const shown = (await evaluate(`window.__status`)).filter((e) => engineLine.test(e.text));
  const spoken = (await evaluate(`window.__live`)).filter((e) => engineLine.test(e.text));
  check(shown.length > 0 && spoken.length === 0, `engine status lines shown in #status (${shown.length}) are not announced (${spoken.length})`);
}
// Nothing is spoken twice: one message per live-region write (a repeat would be the page's old
// text matching and the new hook both writing, or the engine's lines leaking in).
const spoken = await evaluate(`window.__live.map((l) => l.region + ": " + l.text)`);
const repeats = spoken.filter((text, i) => spoken.indexOf(text) !== i);
check(repeats.length === 0, `no live-region message is announced twice (${repeats.length}${repeats.length ? ": " + repeats.slice(0, 3).join(" | ") : ""})`);
const foreign = requests.filter((u) => !u.startsWith(origin) && !u.startsWith("data:") && !u.startsWith("blob:") && u !== "about:blank");
check(foreign.length === 0, `no request outside ${origin} (${foreign.length})`);
fs.writeFileSync(path.join(out, "network.log"), requests.join("\n") + "\n");
fs.writeFileSync(path.join(out, "console-errors.log"), consoleErrors.join("\n") + "\n");
Object.assign(result, { ok: failures.length === 0, failures, requests: requests.length, consoleErrors: consoleErrors.length });
writeJson("result.json", result);
say(`result: ${failures.length} failure(s)`);
stop();
process.exit(failures.length === 0 ? 0 : 1);
