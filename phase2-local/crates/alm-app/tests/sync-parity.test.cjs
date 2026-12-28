// Real Chrome checks for background redraw gating (dirty un-flushed controls, open <details>,
// #printable, data-flush) and internal scroll preservation (.tbl-wrap, #rate-picker) across
// background redraws, dialog open/close, and search/filter actions.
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

async function inChrome(stub, body) {
  const dir = mkdtempSync(join(tmpdir(), "alm-sync-parity-"));
  const html = read("ui/index.html").replace(/<link rel="stylesheet" href="(?:alm|app)\.css">/g, "")
    .replace('<script src="glue.js"></script>', () => `<script>${stub.replaceAll("</", "<\\/")}</script><script>${read("ui/glue.js")}</script>`);
  const file = join(dir, "page.html");
  writeFileSync(file, html);
  const chrome = spawn(browser, ["--headless=new", "--disable-gpu", "--disable-background-networking", "--disable-sync",
    "--no-first-run", "--no-default-browser-check", "--disable-component-update",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1", "--remote-debugging-port=0",
    `--user-data-dir=${join(dir, "profile")}`, "--window-size=1280,900", pathToFileURL(file).href], { stdio: "ignore" });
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
    const until = async (expr, label = expr) => {
      for (let i = 0; i < 80; i++) {
        if (await js(`Boolean(${expr})`)) return;
        await sleep(50);
      }
      throw new Error(`timed out waiting for: ${label}`);
    };
    await call("Page.bringToFront");
    await until('document.getElementById("screen-nav")', "initial page load");
    await body(call, js, until);
  } finally {
    socket?.close();
    chrome.kill();
    await sleep(500);
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

const formPage = (extra = "") =>
  '<template id="screen-session" data-account="Owner A" data-authority="REST · local" data-dot="syncdot ok" data-sync="sync_pull"></template>'
  + '<template id="screen-nav" data-title="Form" data-subtitle="" data-tab="form"></template>'
  + '<form data-action="save"><input name="note" value="initial">'
  + '<select name="sel_default"><option value="a">A</option><option value="b">B</option></select>'
  + '<select name="sel_chosen"><option value="x">X</option><option value="y" selected>Y</option></select>'
  + '<input type="checkbox" name="flag"></form>'
  + '<details><summary>✕</summary><button type="button">Delete</button></details>'
  + '<form data-action="flush_search" data-flush><input id="flush-box" name="q" value=""></form>'
  + '<button id="go-list" type="button" data-action="screen" data-tab="list">List</button>'
  + extra;

const stubBase = (pages) => `
window.__screens = 0;
window.__syncs = 0;
window.__page = "form";
window.__pages = ${JSON.stringify(pages)};
window.__TAURI__ = { core: { invoke: async (command, args) => {
  if (command === "start") return window.__pages.form;
  if (command === "sync_pull") {
    window.__syncs++;
    return { authority: "REST · local", dot: "syncdot ok", changed: true, force: false, html: null };
  }
  if (command === "screen") {
    window.__screens++;
    return window.__pages[args.tab] ?? window.__pages[window.__page];
  }
  if (command === "open_modal") return window.__pages.listModal;
  if (command === "close_modal") return window.__pages.list;
  if (command === "filter_list") return window.__pages.list;
  return window.__pages[window.__page];
} } };`;

const tallRows = (n) => Array.from({ length: n }, (_, i) => `<tr><td style="white-space:nowrap;padding:12px 600px 12px 12px">Row ${i}</td></tr>`).join("");
const listPage = (modal = "") =>
  '<template id="screen-session" data-account="Owner A" data-authority="REST · local" data-dot="syncdot ok" data-sync="sync_pull"></template>'
  + '<template id="screen-nav" data-title="List" data-subtitle="" data-tab="list"></template>'
  + '<button id="btn-open" type="button" data-action="open_modal">Open</button>'
  + '<button id="btn-filter" type="button" data-action="filter_list">Filter</button>'
  + `<div class="tbl-wrap" style="height:150px;width:250px;overflow:auto"><table><tbody>${tallRows(30)}</tbody></table></div>`
  + `<div id="rate-picker" style="height:150px;width:250px;overflow:auto">${Array.from({ length: 30 }, (_, i) => `<div style="padding:10px">Item ${i}</div>`).join("")}</div>`
  + modal;

const pages = {
  form: formPage(),
  printable: formPage('<div id="printable">Print body</div>'),
  busy: formPage('<div id="product-form" data-busy>Product</div>'),
  list: listPage(),
  listModal: listPage('<template id="screen-modal"><div class="modal" aria-label="Edit"><div class="body"><button id="btn-close" class="x" type="button" data-action="close_modal">×</button></div></div></template>'),
};

const triggerSync = async (js, until, wantSyncs) => {
  await js('document.activeElement?.blur(); window.dispatchEvent(new Event("online"));');
  await until(`window.__syncs >= ${wantSyncs}`, "sync_pull completed");
  await sleep(150);
};

test("background redraw skips dirty controls, open details, #printable, and data-busy, but redraws untouched and data-flush", { skip: !browser && "Chrome/Chromium is not installed", timeout: 120000 }, async () => {
  await inChrome(stubBase(pages), async (_call, js, until) => {
    // Wait for the immediate post-start check so step 1 measures its own online trigger.
    await until("window.__syncs >= 1", "startup sync_pull completed");
    await sleep(150);
    // 1. Untouched page (including a select with no selected attribute) redraws.
    let s = await js("window.__syncs");
    const screensBefore = await js("window.__screens");
    await js('window.__mark = document.createElement("i"); window.__mark.id = "zz-mark"; document.getElementById("view").append(window.__mark);');
    await triggerSync(js, until, s + 1);
    assert.equal(await js('Boolean(document.getElementById("zz-mark"))'), false, "untouched page should redraw");
    assert.equal(await js("window.__screens"), screensBefore + 1);

    // 2. Touched text box without an id, blurred.
    s = await js("window.__syncs");
    await js('const el = document.querySelector("[name=note]"); el.value = "typed"; window.__mark = document.createElement("i"); window.__mark.id = "zz-mark"; document.getElementById("view").append(window.__mark);');
    await triggerSync(js, until, s + 1);
    assert.equal(await js('Boolean(document.getElementById("zz-mark"))'), true, "dirty text box without id blocks redraw");
    assert.equal(await js('document.querySelector("[name=note]").value'), "typed");

    // 3. Reset via screen switch, then touch select without defaultSelected.
    await js('window.__screens = 0; window.__page = "form";');
    await js('document.querySelector("[name=note]").value = "initial"; const sel = document.querySelector("[name=sel_default]"); sel.value = "b";');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 0, "dirty select without defaultSelected blocks redraw");
    assert.equal(await js('document.querySelector("[name=sel_default]").value'), "b");

    // 4. Reset, then touch select with defaultSelected.
    await js('document.querySelector("[name=sel_default]").value = "a"; document.querySelector("[name=sel_chosen]").value = "x";');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 0, "dirty select with defaultSelected blocks redraw");
    assert.equal(await js('document.querySelector("[name=sel_chosen]").value'), "x");

    // 5. Reset, then toggle checkbox.
    await js('document.querySelector("[name=sel_chosen]").value = "y"; document.querySelector("[name=flag]").checked = true;');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 0, "dirty checkbox blocks redraw");
    assert.equal(await js('document.querySelector("[name=flag]").checked'), true);

    // 6. Reset, then open <details>.
    await js('document.querySelector("[name=flag]").checked = false; document.querySelector("#view details").open = true;');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 0, "open <details> blocks redraw");
    assert.equal(await js('document.querySelector("#view details").open'), true);

    // 7. Close <details>, type in form[data-flush] box, blur -> MUST still redraw.
    await js('document.querySelector("#view details").open = false; document.getElementById("flush-box").value = "lime";');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 1, "form[data-flush] input must not block redraw");

    // 8. #printable blocks redraw.
    await js('window.__screens = 0; window.__page = "printable"; document.getElementById("view").innerHTML = window.__pages.printable;');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 0, "#printable blocks redraw");

    // 9. [data-busy] blocks redraw.
    await js('window.__screens = 0; window.__page = "busy"; document.getElementById("view").innerHTML = window.__pages.busy;');
    s = await js("window.__syncs");
    await triggerSync(js, until, s + 1);
    assert.equal(await js("window.__screens"), 0, "[data-busy] blocks redraw");
  });
});

test("internal list scroll is preserved on background redraw and modal open/close, reset on filter", { skip: !browser && "Chrome/Chromium is not installed", timeout: 120000 }, async () => {
  await inChrome(stubBase(pages), async (_call, js, until) => {
    await js('window.__page = "list"; document.getElementById("go-list").click();');
    await until('document.querySelector("#view .tbl-wrap")', "list screen loaded");
    await js('window.__screens = 0; window.__syncs = 0;');
    await js(`(() => {
      const w = document.querySelector("#view .tbl-wrap");
      w.scrollTop = 250; w.scrollLeft = 80;
      document.getElementById("rate-picker").scrollTop = 180;
    })()`);
    await triggerSync(js, until, 1);
    await until('window.__screens >= 1', "background redraw");
    await sleep(100);
    assert.deepEqual(
      await js('(() => { const w = document.querySelector("#view .tbl-wrap"); const r = document.getElementById("rate-picker"); return [w.scrollTop, w.scrollLeft, r.scrollTop]; })()'),
      [250, 80, 180],
      "background redraw keeps .tbl-wrap and #rate-picker scroll positions"
    );

    // Opening a modal over the same screen keeps inner list scroll.
    await js('document.getElementById("btn-open").click();');
    await until('document.getElementById("overlay").classList.contains("show")');
    assert.deepEqual(
      await js('(() => { const w = document.querySelector("#view .tbl-wrap"); return [w.scrollTop, w.scrollLeft]; })()'),
      [250, 80],
      "opening modal keeps .tbl-wrap scroll"
    );

    // Closing the modal over the same screen keeps inner list scroll.
    await js('document.getElementById("btn-close").click();');
    await until('!document.getElementById("overlay").classList.contains("show")');
    assert.deepEqual(
      await js('(() => { const w = document.querySelector("#view .tbl-wrap"); return [w.scrollTop, w.scrollLeft]; })()'),
      [250, 80],
      "closing modal keeps .tbl-wrap scroll"
    );

    // Filtering/searching on the same screen (no modal before/after, not background) resets to top.
    await js('document.getElementById("btn-filter").click();');
    await sleep(100);
    assert.deepEqual(
      await js('(() => { const w = document.querySelector("#view .tbl-wrap"); const r = document.getElementById("rate-picker"); return [w.scrollTop, w.scrollLeft, r.scrollTop]; })()'),
      [0, 0, 0],
      "filter resets inner list scroll to top"
    );
  });
});
