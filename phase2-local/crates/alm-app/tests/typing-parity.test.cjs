// Real key presses (DevTools protocol) into the app's own date and email boxes, taken from each
// view's source, with this tree's glue.js and a stubbed Rust side whose live replies have the
// shape each view's live command sends. A key every 400 ms lets each live reply land between
// keys: the box being typed in must keep what was typed (a date restarted at its first part
// came out as 0006-02-11, an email as "ni.pohs@mar").
const assert = require("node:assert/strict");
const { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { spawn } = require("node:child_process");
const { test } = require("node:test");
const { pathToFileURL } = require("node:url");

const browser = [
  process.env.ALM_TEST_CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
  process.env.PROGRAMFILES && join(process.env.PROGRAMFILES, "Google/Chrome/Application/chrome.exe"),
].find((path) => path && existsSync(path));
const read = (path) => readFileSync(join(__dirname, "..", path), "utf8");
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const tag = (src, re) => {
  const found = src.match(re);
  assert.ok(found, `markup not found: ${re}`);
  return found[0];
};
// A Rust format string's tag with its placeholders filled.
const filled = (html, value) => html.replace(/value="\{[a-z]*\}"/, `value="${value}"`).replace(/\{[a-z0-9]*\}/g, "");

const day = "2026-12-27";
const bill = read("src/views/bill.rs");
const edit = read("src/views/sale_edit.rs");
const drafts = read("src/views/drafts.rs");
const gst = read("src/views/gst_sales/form.rs");

const billForm = filled(tag(bill, /<form id="bill-header"[^>]*>/), "")
  + filled(tag(bill, /<input id="bill-date"[^>]*>/), day) + "</form>";
const editForm = filled(tag(edit, /<form id="edit-form"[^>]*>/), "1")
  + filled(tag(edit, /<input id="edit-date"[^>]*>/), day)
  + '<div id="edit-note"></div><div id="edit-items">e</div><div id="edit-totals">t</div></form>';
const reviewForm = '<form data-action="sale_prepare" data-payload="terms" data-live="pay_live" data-target="pay-totals">'
  + filled(tag(drafts, /<input id="pay-date"[^>]*>/), day) + '<div id="pay-totals">p</div></form>';
const gstTag = tag(gst, /<form data-action="gst_submit"[^>]*>/);
const gstTarget = gstTag.match(/data-target="([a-z-]+)"/)[1];
const box = (id, name, extra) => `<div><label>x <input class="inp" id="${id}" name="${name}" value=""${extra}></label></div>`;
const gstForm = gstTag
  + box("gst-email", "cust_email", ' type="email" inputmode="email"')
  + box("gst-date", "date", ' type="date"').replace('value=""', `value="${day}"`)
  + '<div id="gst-gstin-note"></div><div id="gst-state-box"></div><div id="gst-pos-box"></div><div id="gst-eway-note"></div><div id="gst-lines">l</div></form>';

const page = '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Typing" data-subtitle="" data-tab="typing"></template>'
  + `<div id="f-bill">${billForm}<div id="bill-body">b</div></div>`
  + `<div id="f-edit">${editForm}</div>`
  + `<div id="f-review">${reviewForm}</div>`
  + `<div id="f-gst">${gstForm}</div>`;
// Each live command answers as the app's does: New Bill and Owner review one part, Edit Bill and
// the GST form several, none holding the boxes typed in here.
const replies = {
  bill_header_live: '<div id="bill-body">b</div>',
  sale_edit_live: '<div id="edit-note"></div><div id="edit-items">e</div><div id="edit-totals">t</div>',
  pay_live: '<div id="pay-totals">p</div>',
  gst_live: '<div id="gst-gstin-note"></div><div id="gst-state-box"></div><div id="gst-pos-box"></div><div id="gst-eway-note"></div><div id="gst-lines">l</div>',
};
const stub = `window.__live = 0; window.__TAURI__ = { core: { invoke: async (command) => {
  const replies = ${JSON.stringify(replies)};
  if (replies[command] !== undefined) { window.__live++; return replies[command]; }
  return ${JSON.stringify(page)};
} } };`;

test("a date or email typed a key at a time keeps what was typed as live replies land", { skip: !browser && "Chrome/Chromium is not installed", timeout: 240000 }, async () => {
  assert.equal(gstTarget, "gst-lines", "the GST header is outside the part the live reply draws");
  const dir = mkdtempSync(join(tmpdir(), "alm-typing-"));
  const html = read("ui/index.html").replace(/<link rel="stylesheet" href="(?:alm|app)\.css">/g, "")
    .replace('<script src="glue.js"></script>', () => `<script>${stub.replaceAll("</", "<\\/")}</script><script>${read("ui/glue.js")}</script>`);
  const file = join(dir, "page.html");
  writeFileSync(file, html);
  const chrome = spawn(browser, ["--headless=new", "--disable-gpu", "--disable-background-networking", "--disable-sync",
    "--no-first-run", "--no-default-browser-check", "--disable-component-update",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1", "--remote-debugging-port=0",
    `--user-data-dir=${join(dir, "profile")}`, "--window-size=1280,1400", pathToFileURL(file).href], { stdio: "ignore" });
  let socket;
  try {
    const portFile = join(dir, "profile", "DevToolsActivePort");
    for (let i = 0; i < 150 && !existsSync(portFile); i++) await sleep(100);
    const port = readFileSync(portFile, "utf8").split("\n")[0];
    let tab;
    for (let i = 0; i < 80 && !tab; i++) {
      tab = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json())
        .find((t) => t.type === "page" && t.url.startsWith("file:"));
      if (!tab) await sleep(100);
    }
    socket = new WebSocket(tab.webSocketDebuggerUrl);
    await new Promise((done, fail) => { socket.onopen = done; socket.onerror = fail; });
    let next = 0;
    const waiting = new Map();
    socket.onmessage = (message) => {
      const data = JSON.parse(message.data);
      if (waiting.has(data.id)) {
        waiting.get(data.id)(data);
        waiting.delete(data.id);
      }
    };
    const call = (method, params = {}) => new Promise((done) => {
      const id = ++next;
      waiting.set(id, done);
      socket.send(JSON.stringify({ id, method, params }));
    });
    const js = async (expression) => {
      const reply = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
      assert.ok(!reply.result.exceptionDetails, JSON.stringify(reply.result.exceptionDetails));
      return reply.result.result.value;
    };
    const code = (ch) => ({ ".": 190, "@": 50 })[ch] ?? ch.toUpperCase().charCodeAt(0);
    const key = async (ch, gap) => {
      await call("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch, unmodifiedText: ch, windowsVirtualKeyCode: code(ch) });
      await call("Input.dispatchKeyEvent", { type: "keyUp", key: ch, windowsVirtualKeyCode: code(ch) });
      await sleep(gap);
    };
    await call("Page.bringToFront");
    await sleep(800);
    for (const [name, form, field, text, want] of [
      ["New Bill date", "f-bill", "date", "11112026", "2026-11-11"],
      ["Edit Bill date", "f-edit", "date", "11112026", "2026-11-11"],
      ["Owner review date", "f-review", "date", "11112026", "2026-11-11"],
      ["GST form date", "f-gst", "date", "11112026", "2026-11-11"],
      ["GST form email", "f-gst", "cust_email", "ram@shop.in", "ram@shop.in"],
    ]) {
      for (const gap of [120, 400]) {
        await call("Page.reload");
        await sleep(900);
        await js(`window.__live = 0; document.querySelector('#${form} [name="${field}"]').focus(); 1`);
        for (const ch of text) await key(ch, gap);
        await sleep(700);
        const value = await js(`document.querySelector('#${form} [name="${field}"]').value`);
        assert.equal(value, want, `${name}, a key every ${gap} ms`);
        if (gap === 400) assert.ok(await js("window.__live") > 1, `${name}: live replies landed while typing`);
      }
    }
  } finally {
    socket?.close();
    chrome.kill();
    await sleep(500);
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
});
