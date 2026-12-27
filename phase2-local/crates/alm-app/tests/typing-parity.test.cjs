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

// Opens Chrome on the app's page with `stub` and this tree's glue.js, then runs `body` with the
// DevTools `call` and an evaluating `js`.
async function inChrome(stub, body) {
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
    await call("Page.bringToFront");
    await sleep(800);
    await body(call, js);
  } finally {
    socket?.close();
    chrome.kill();
    await sleep(500);
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

const code = (ch) => ({ ".": 190, "@": 50 })[ch] ?? ch.toUpperCase().charCodeAt(0);
const press = async (call, ch, gap) => {
  await call("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch, unmodifiedText: ch, windowsVirtualKeyCode: code(ch) });
  await call("Input.dispatchKeyEvent", { type: "keyUp", key: ch, windowsVirtualKeyCode: code(ch) });
  await sleep(gap);
};

test("a date or email typed a key at a time keeps what was typed as live replies land", { skip: !browser && "Chrome/Chromium is not installed", timeout: 240000 }, async () => {
  assert.equal(gstTarget, "gst-lines", "the GST header is outside the part the live reply draws");
  await inChrome(stub, async (call, js) => {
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
        for (const ch of text) await press(call, ch, gap);
        await sleep(700);
        const value = await js(`document.querySelector('#${form} [name="${field}"]').value`);
        assert.equal(value, want, `${name}, a key every ${gap} ms`);
        if (gap === 400) assert.ok(await js("window.__live") > 1, `${name}: live replies landed while typing`);
      }
    }
  });
});

// An input method (Hindi typing, most Android keyboards) composes a word before writing it.
// Here the live replies draw the box being composed in again, with what was sent: a box replaced
// in the middle of the word got the whole word written again ("nnanam…namasteनमस्ते"), and the
// GSTIN box written in capitals during the word came out as "27A27AA27AAA27AAAP27AAAP".
const products = read("src/views/products.rs");
const at = (html) => filled(html, "@v@");
const productTag = filled(tag(products, /<form data-action="product_save"[^>]*>/), "");
const productItem = tag(products, /<input class="inp" id="product-item"[^>]*>/);
const productSell = filled(tag(products, /<input class="inp num" id="product-sell"[^>]*>/), "");
const composedParts = {
  bill_header_live: `<div id="bill-body">${at(tag(bill, /<input id="bill-note"[^>]*>/))}</div>`,
  sale_edit_live: '<div id="edit-note"></div><div id="edit-items">e</div>'
    + `<div class="card" id="edit-totals">${at(tag(edit, /<input id="edit-bill-note"[^>]*>/))}</div>`,
  product_preview: `<div class="card" id="product-form">${productTag}${at(productItem)}${productSell}</form></div>`,
  gst_live: replies.gst_live,
};
const sentValue = { bill_header_live: "note", sale_edit_live: "note", product_preview: "item", gst_live: "gstin" };
const drawn = (command) => composedParts[command].replace("@v@", "");
const composedPage = '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Typing" data-subtitle="" data-tab="typing"></template>'
  + `<div id="f-bill">${billForm}${drawn("bill_header_live")}</div>`
  + `<div id="f-edit">${editForm.replace(/<div id="edit-note">.*<\/form>$/, "")}${drawn("sale_edit_live")}</form></div>`
  + `<div id="f-product">${drawn("product_preview")}</div>`
  + `<div id="f-gst">${gstTag}${box("gst-gstin", "gstin", ' type="text" data-upper')}${replies.gst_live}</form></div>`;
const composedStub = `window.__live = 0; window.__sent = {};
const esc = (text) => String(text).replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
window.__TAURI__ = { core: { invoke: async (command, args) => {
  const parts = ${JSON.stringify(composedParts)}, sent = ${JSON.stringify(sentValue)};
  if (parts[command] === undefined) return ${JSON.stringify(composedPage)};
  const terms = args.terms || args.header || {};
  window.__live++;
  window.__sent[command] = terms[sent[command]];
  return parts[command].replace("@v@", esc(terms[sent[command]] ?? ""));
} } };`;

test("a word composed with an input method is written once as live replies draw its box again", { skip: !browser && "Chrome/Chromium is not installed", timeout: 240000 }, async () => {
  assert.ok(/"gst-gstin",\s*"gstin",[^)]*\{CODE_INPUT\} data-upper/.test(gst), "the GSTIN box is written in capitals");
  await inChrome(composedStub, async (call, js) => {
    const word = ["n", "na", "nam", "nama", "namas", "namast", "namaste"];
    for (const [name, id, command, steps, commit, want] of [
      ["New Bill note", "bill-note", "bill_header_live", word, "नमस्ते", "नमस्ते"],
      ["Edit Bill note", "edit-bill-note", "sale_edit_live", word, "नमस्ते", "नमस्ते"],
      ["the product's Item Name", "product-item", "product_preview", word, "नमस्ते", "नमस्ते"],
      ["GSTIN in small letters", "gst-gstin", "gst_live", ["2", "27", "27a", "27aa", "27aaa", "27aaap"], "27aaap", "27AAAP"],
    ]) {
      await call("Page.reload");
      await sleep(900);
      await js(`window.__live = 0; document.getElementById("${id}").focus(); 1`);
      for (const text of steps) {
        await call("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
        await sleep(400);
      }
      assert.ok(await js("window.__live") > 1, `${name}: live replies landed during the word`);
      await call("Input.insertText", { text: commit });
      await sleep(900);
      assert.equal(await js(`document.getElementById("${id}").value`), want, `${name}, composed 400 ms a step`);
      assert.equal(await js(`window.__sent.${command}`), want, `${name}: the update sent after the word`);
      if (id === "gst-gstin") continue;
      // Keys typed without an input method still land as typed.
      await call("Page.reload");
      await sleep(900);
      await js(`document.getElementById("${id}").focus(); 1`);
      for (const ch of "by Ram") await press(call, ch, 400);
      await sleep(700);
      assert.equal(await js(`document.getElementById("${id}").value`), "by Ram", `${name}, a key every 400 ms`);
    }
  });
});

// Items 1, 2 and 6 in Chrome with real keys and slowed replies (600-700 ms).
const slowParityStub = `
window.__delay = 650;
window.__state = {
  bill: { unit: "Packet", rate: "60.00", qty: "1", loading: "0", item_q: "", item_qty: "1", rowProduct: "1" },
  edit: { unit: "Packet", rate: "60.00", qty: "1", add_q: "", add_qty: "1" },
  gst: { customer: "", item_0: "" },
};
const normal = (unit) => (unit === "Piece" ? "12.50" : "60.00");
const fmt2 = (v) => { const n = Number(v); return Number.isFinite(n) ? n.toFixed(2) : v; };
const applyLine = (s, terms, unitKey, rateKey, qtyKey) => {
  const changed = (terms._changed || "").split(/\\s+/).filter(Boolean);
  const up = changed.lastIndexOf(unitKey);
  const rp = changed.lastIndexOf(rateKey);
  if (terms[qtyKey] !== undefined) s.qty = terms[qtyKey];
  if (up >= 0) s.unit = terms[unitKey];
  if (rp >= 0 && rp > up) s.rate = fmt2(terms[rateKey]);
  else if (up >= 0) s.rate = normal(s.unit);
};
const esc = (t) => String(t).replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
const billBody = () => {
  const s = window.__state.bill;
  return '<div id="bill-body">'
    + '<form class="bill-line" data-action="bill_quantity" data-payload="terms" data-line="1" data-product="' + s.rowProduct + '" data-live="bill_live" data-target="bill-body">'
    + '<input type="hidden" name="line" value="1">'
    + '<select id="bill-unit-1" name="unit"><option value="Packet"' + (s.unit === "Packet" ? " selected" : "") + '>Packet</option><option value="Piece"' + (s.unit === "Piece" ? " selected" : "") + '>Piece</option></select>'
    + '<input id="bill-rate-1" name="rate" inputmode="decimal" value="' + esc(s.rate) + '" data-select>'
    + '<input id="bill-qty-1" name="qty" inputmode="numeric" value="' + esc(s.qty) + '" data-select>'
    + '</form>'
    + '<form id="bill-item" data-action="bill_add" data-payload="line">'
    + '<div class="autobox"><input id="bill-item-q" name="product_q" data-search="bill_item_search" aria-controls="bill-item-list" value=""><button type="button" data-search-open>Browse</button><div class="autolist" id="bill-item-list"></div></div>'
    + '<input id="bill-item-qty" name="quantity" inputmode="numeric" value="1">'
    + '</form>'
    + '<input id="bill-loading" form="bill-header" name="loading" inputmode="decimal" value="' + esc(s.loading) + '">'
    + '</div>';
};
const billPage = () => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="New Bill" data-subtitle="" data-tab="bill"></template>'
  + '<form id="bill-header" data-action="bill_header" data-payload="header" data-live="bill_header_live" data-target="bill-body" data-flush>'
  + '<input id="bill-customer" name="customer_q" value="Buyer">'
  + '<button id="bill-save" type="submit" name="intent" value="save">Save</button>'
  + '</form>'
  + billBody();
const editParts = () => {
  const s = window.__state.edit;
  return '<div id="edit-note"></div>'
    + '<div id="edit-items">'
    + '<select id="edit-unit-0" name="unit_0"><option value="Packet"' + (s.unit === "Packet" ? " selected" : "") + '>Packet</option><option value="Piece"' + (s.unit === "Piece" ? " selected" : "") + '>Piece</option></select>'
    + '<input id="edit-rate-0" name="rate_0" inputmode="decimal" value="' + esc(s.rate) + '" data-select>'
    + '<input id="edit-qty-0" name="qty_0" inputmode="numeric" value="' + esc(s.qty) + '" data-select>'
    + '<div class="autobox"><input id="edit-item-q" name="add_q" data-search="sale_edit_item_search" aria-controls="edit-item-list" value="" data-keep><button type="button" data-search-open>Browse</button><div class="autolist" id="edit-item-list"></div></div>'
    + '<input id="edit-add-qty" name="add_qty" inputmode="numeric" value="1" data-keep>'
    + '</div>'
    + '<div id="edit-totals"></div>';
};
const editPage = () => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Sales" data-subtitle="" data-tab="sales"></template>'
  + '<template id="screen-modal"><div class="modal"><div class="body"><form id="edit-form" data-action="sale_edit_save" data-payload="terms" data-live="sale_edit_live" data-target="edit-items" data-flush novalidate>'
  + editParts()
  + '</form></div></div></template>';
const gstLines = () => '<div id="gst-lines"><div class="autobox"><input id="gst-item-0" name="item_0" data-search="gst_item_search" aria-controls="gst-item-list-0" value="' + esc(window.__state.gst.item_0) + '"><button type="button" data-search-open>Browse</button><div class="autolist" id="gst-item-list-0"></div></div></div>';
const gstPage = () => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="GST" data-subtitle="" data-tab="gstsales"></template>'
  + '<form data-action="gst_submit" data-payload="terms" data-live="gst_live" data-target="gst-lines">'
  + '<input id="gst-customer" name="customer" value="' + esc(window.__state.gst.customer) + '">'
  + '<div id="gst-gstin-note"></div><div id="gst-state-box"></div><div id="gst-pos-box"></div><div id="gst-eway-note"></div>'
  + gstLines() + '</form>';
const wait = () => new Promise((d) => setTimeout(d, window.__delay));
window.__inflight = 0; window.__done = 0;
window.__TAURI__ = { core: { invoke: async (command, args) => {
  if (command === "start" || command === "bill_screen") return billPage();
  if (command === "edit_screen") return editPage();
  if (command === "gst_screen") return gstPage();
  if (/_search$/.test(command)) return '<div role="option"><button type="button" data-fill="x=1">Synthetic Lime</button></div>';
  window.__inflight += 1;
  try {
    await wait();
    if (command === "bill_live") { applyLine(window.__state.bill, args.terms, "unit", "rate", "qty"); return billBody(); }
    if (command === "bill_header_live") { if (args.header.loading !== undefined) window.__state.bill.loading = args.header.loading; return billBody(); }
    if (command === "bill_header") {
      if (window.__nextProduct) window.__state.bill.rowProduct = window.__nextProduct;
      return billPage();
    }
    if (command === "sale_edit_live") { applyLine(window.__state.edit, args.terms, "unit_0", "rate_0", "qty_0"); return editParts(); }
    if (command === "gst_live") {
      window.__state.gst.customer = args.terms.customer ?? "";
      window.__state.gst.item_0 = args.terms.item_0 ?? "";
      return '<div id="gst-gstin-note"></div><div id="gst-state-box"></div><div id="gst-pos-box"></div><div id="gst-eway-note"></div>' + gstLines();
    }
    return billPage();
  } finally {
    window.__inflight -= 1;
    window.__done += 1;
  }
} } };`;

test("fast typing, Tab-replace, and typing during slow replies keep every figure on New Bill, Edit Bill, and GST", { skip: !browser && "Chrome/Chromium is not installed", timeout: 240000 }, async () => {
  await inChrome(slowParityStub, async (call, js) => {
    const until = async (expr, label, limit = 8000) => {
      const deadline = Date.now() + limit;
      while (Date.now() < deadline) {
        if (await js(`Boolean(${expr})`)) return;
        await sleep(50);
      }
      assert.fail(`timed out waiting for ${label}`);
    };
    const typeText = async (text, gap = 30) => {
      for (const ch of text) {
        await call("Input.insertText", { text: ch });
        await sleep(gap);
      }
    };
    const tab = async () => {
      for (const type of ["keyDown", "keyUp"]) {
        await call("Input.dispatchKeyEvent", { type, key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
      }
      await sleep(30);
    };
    const reset = async (cmd) => {
      await call("Page.reload");
      await until('document.getElementById("bill-rate-1")', "initial bill page");
      if (cmd) {
        await js(`window.__TAURI__.core.invoke(${JSON.stringify(cmd)}).then((h) => { document.getElementById("view").innerHTML = h; const m = document.getElementById("view").querySelector("#screen-modal"); document.getElementById("modalmount").replaceChildren(...(m ? [m.content] : [])); document.getElementById("overlay").classList.toggle("show", Boolean(m)); });`);
        await until(cmd === "edit_screen" ? 'document.getElementById("edit-rate-0")' : 'document.getElementById("gst-customer")', cmd);
      }
    };
    const val = (id) => js(`document.getElementById(${JSON.stringify(id)})?.value`);
    const selectAll = (id) => js(`(() => { const e = document.getElementById(${JSON.stringify(id)}); e.focus(); e.select(); })()`);
    const done = () => js("window.__done");

    // Item 1: New Bill fast rate 77, Tab, qty 4 with no pause; unit Piece then rate 9; rate then unit.
    let mark = await done();
    await selectAll("bill-rate-1");
    await typeText("77");
    await tab();
    await typeText("4");
    await until(`window.__done > ${mark} && window.__inflight === 0 && document.getElementById("bill-rate-1")?.value === "77.00" && document.getElementById("bill-qty-1")?.value === "4"`, "New Bill fast rate+qty");
    assert.deepEqual([await val("bill-rate-1"), await val("bill-qty-1")], ["77.00", "4"], "New Bill fast rate+qty");

    mark = await done();
    await js('(() => { const e = document.getElementById("bill-unit-1"); e.focus(); e.value = "Piece"; e.dispatchEvent(new Event("input", { bubbles: true })); })()');
    await selectAll("bill-rate-1");
    await typeText("9");
    await until(`window.__done > ${mark} && window.__inflight === 0 && window.__state.bill.unit === "Piece" && window.__state.bill.rate === "9.00"`, "New Bill unit+rate");
    assert.deepEqual([await val("bill-unit-1"), await val("bill-rate-1")], ["Piece", "9"], "New Bill unit+rate kept while focused");
    await js('document.getElementById("bill-loading").focus()');
    assert.deepEqual([await val("bill-unit-1"), await val("bill-rate-1")], ["Piece", "9.00"], "New Bill unit+rate formatted on blur");

    mark = await done();
    await selectAll("bill-rate-1");
    await typeText("55");
    await js('(() => { const e = document.getElementById("bill-unit-1"); e.focus(); e.value = "Packet"; e.dispatchEvent(new Event("input", { bubbles: true })); })()');
    await until(`window.__done > ${mark} && window.__inflight === 0 && document.getElementById("bill-unit-1")?.value === "Packet" && document.getElementById("bill-rate-1")?.value === "60.00"`, "New Bill rate then unit resets");
    assert.deepEqual([await val("bill-unit-1"), await val("bill-rate-1")], ["Packet", "60.00"], "New Bill rate then unit resets");

    // Item 2: New Bill rate, Tab, wait through live reply, type 3 -> "3" (not "31").
    await reset();
    mark = await done();
    await selectAll("bill-rate-1");
    await typeText("50");
    await tab();
    await until(`window.__done > ${mark} && window.__inflight === 0`, "New Bill rate reply before typing 3");
    mark = await done();
    await typeText("3");
    await until(`window.__done > ${mark} && window.__inflight === 0`, "New Bill qty 3 reply");
    assert.equal(await val("bill-qty-1"), "3", "New Bill Tab-replace after slow reply");

    // Item 1 & 2 on Edit Bill.
    await reset("edit_screen");
    mark = await done();
    await selectAll("edit-rate-0");
    await typeText("77");
    await tab();
    await typeText("4");
    await until(`window.__done > ${mark} && window.__inflight === 0 && document.getElementById("edit-rate-0")?.value === "77.00" && document.getElementById("edit-qty-0")?.value === "4"`, "Edit Bill fast rate+qty");
    assert.deepEqual([await val("edit-rate-0"), await val("edit-qty-0")], ["77.00", "4"], "Edit Bill fast rate+qty");

    mark = await done();
    await js('(() => { const e = document.getElementById("edit-unit-0"); e.focus(); e.value = "Piece"; e.dispatchEvent(new Event("input", { bubbles: true })); })()');
    await selectAll("edit-rate-0");
    await typeText("9");
    await until(`window.__done > ${mark} && window.__inflight === 0 && window.__state.edit.unit === "Piece" && window.__state.edit.rate === "9.00"`, "Edit Bill unit+rate");
    assert.deepEqual([await val("edit-unit-0"), await val("edit-rate-0")], ["Piece", "9"], "Edit Bill unit+rate kept while focused");
    await js('document.getElementById("edit-add-qty").focus()');
    assert.deepEqual([await val("edit-unit-0"), await val("edit-rate-0")], ["Piece", "9.00"], "Edit Bill unit+rate formatted on blur");

    mark = await done();
    await selectAll("edit-rate-0");
    await typeText("55");
    await js('(() => { const e = document.getElementById("edit-unit-0"); e.focus(); e.value = "Packet"; e.dispatchEvent(new Event("input", { bubbles: true })); })()');
    await until(`window.__done > ${mark} && window.__inflight === 0 && document.getElementById("edit-unit-0")?.value === "Packet" && document.getElementById("edit-rate-0")?.value === "60.00"`, "Edit Bill rate then unit resets");
    assert.deepEqual([await val("edit-unit-0"), await val("edit-rate-0")], ["Packet", "60.00"], "Edit Bill rate then unit resets");

    await reset("edit_screen");
    mark = await done();
    await selectAll("edit-rate-0");
    await typeText("50");
    await tab();
    await until(`window.__done > ${mark} && window.__inflight === 0`, "Edit Bill rate reply before typing 3");
    mark = await done();
    await typeText("3");
    await until(`window.__done > ${mark} && window.__inflight === 0`, "Edit Bill qty 3 reply");
    assert.equal(await val("edit-qty-0"), "3", "Edit Bill Tab-replace after slow reply");

    // Item 6: New Bill item & qty typed while loading charge reply is in flight.
    await reset();
    mark = await done();
    await selectAll("bill-loading");
    await typeText("2", 60);
    await js('document.getElementById("bill-item-q").focus()');
    await typeText("Synthetic", 80);
    await selectAll("bill-item-qty");
    await typeText("6", 60);
    await until(`window.__done > ${mark} && window.__inflight === 0`, "New Bill loading reply");
    assert.deepEqual([await val("bill-loading"), await val("bill-item-q"), await val("bill-item-qty")], ["2", "Synthetic", "6"], "New Bill item & qty kept");

    // Item 6: typing after pressing Save before slow new page returns (same row kept, different row skipped).
    await reset();
    mark = await done();
    await js('document.getElementById("bill-save").click()');
    await until('window.__inflight > 0', "Save in flight");
    await selectAll("bill-item-q");
    await typeText("Lime", 30);
    await until(`window.__done > ${mark} && window.__inflight === 0 && Boolean(document.querySelector("#bill-item-list.show button"))`, "Save reply and reopened list");
    assert.equal(await val("bill-item-q"), "Lime", "typed after press kept on same form");
    assert.equal(await js('Boolean(document.querySelector("#bill-item-list.show button"))'), true, "search list reopened");

    mark = await done();
    await js('window.__nextProduct = "2"; document.getElementById("bill-save").click()');
    await until('window.__inflight > 0', "second Save in flight");
    await selectAll("bill-qty-1");
    await typeText("9", 30);
    await until(`window.__done > ${mark} && window.__inflight === 0`, "second Save reply");
    assert.equal(await val("bill-qty-1"), "1", "never put into another product's row");

    // Item 6: GST form item typed while customer reply is in flight.
    await reset("gst_screen");
    mark = await done();
    await js('document.getElementById("gst-customer").focus()');
    await typeText("Buyer", 60);
    await js('document.getElementById("gst-item-0").focus()');
    await typeText("Synthetic", 80);
    await until(`window.__done > ${mark} && window.__inflight === 0 && Boolean(document.querySelector("#gst-item-list-0.show button"))`, "GST reply and list");
    assert.deepEqual([await val("gst-customer"), await val("gst-item-0")], ["Buyer", "Synthetic"], "GST item kept");
    assert.equal(await js('Boolean(document.querySelector("#gst-item-list-0.show button"))'), true, "GST list open");

    // Item 6: Edit Bill item & add-qty typed while a line's quantity reply is in flight.
    await reset("edit_screen");
    mark = await done();
    await selectAll("edit-qty-0");
    await typeText("2", 60);
    await selectAll("edit-add-qty");
    await typeText("5", 60);
    await js('document.getElementById("edit-item-q").focus()');
    await typeText("synth", 80);
    await until(`window.__done > ${mark} && window.__inflight === 0 && Boolean(document.querySelector("#edit-item-list.show button"))`, "Edit Bill reply and list");
    assert.deepEqual([await val("edit-qty-0"), await val("edit-add-qty"), await val("edit-item-q")], ["2", "5", "synth"], "Edit Bill item & add-qty kept");
    assert.equal(await js('Boolean(document.querySelector("#edit-item-list.show button"))'), true, "Edit Bill list open");
  });
});
