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

// Names of the kinds a shop writes, the same ones each time, in the browser's own order; those it
// holds equal ("2", "२") by their characters.
function namesInOrder() {
  let seed = 7;
  const pick = (list) => list[(seed = (seed * 48271) % 2147483647) % list.length];
  const marks = [..."_-‐‑–—―,;:!¡?¿.…·।॥'‘’‹›\"“”«»()[]{}§¶@*/\\&#%‰†‡•′॰`´^¯¨¸°©®←→+±÷×<=>¬|¦~−★ॱ¤¢$£¥€₹\u00a0\u202f\t"];
  const words = ["apple", "Apple", "APPLE", "Zebra", "zebra", "a", "A", "b", "Ab", "aB", "Ram", "ram", "Ram Lal", "Ramlal", "Synthetic", "Soda",
    "soda", "Lime", "lime", "Cola", "2", "10", "100", "9", "1.5", "२", "१०", "०९", "राम", "रामलाल", "राम लाल", "शर्मा", "किराना", "किला", "क\u093cिला",
    "\u0958िला", "जीरा", "ज\u093cीरा", "\u095bीरा", "फल", "\u095eल", "चाँद", "चांद", "चाद", "दुख", "दुःख", "दूध", "श्री", "श्रीराम", "क्ष", "क्\u200dष", "क्\u200cष", "ॐ", "ऑयल"];
  const devanagari = Array.from({ length: 128 }, (_, i) => String.fromCharCode(0x900 + i));
  const latin = [..."abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"];
  const names = [...marks, ...latin, ...devanagari].flatMap((c) => [`a${c}b`, `${c}a`]);
  while (names.length < 900) names.push(pick(words) + pick([" ", " ", "", "  ", ...marks]) + pick(words) + pick(["", "", " ", ")", "s", "S", "’s"]));
  return [...new Set(names)].sort((a, b) => a.localeCompare(b) || (a < b ? -1 : 1));
}

test("names sort in Chrome as the core pins them", { skip: !browser && "Chrome/Chromium is not installed", timeout: 60000 }, async () => {
  await inChrome(stub, async (call, js) => {
    const pinned = read("../alm-core/tests/names_in_order.txt").split("\n").slice(0, -1);
    assert.deepEqual(await js(`(${namesInOrder})()`), pinned);
  });
});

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

// The searches over the lists, as `live_search` writes their row; each answer is its list alone,
// after 350 ms. Sales draws its cards with its list, which stands inside #sales-list.
const searchRow = tag(read("src/views/widgets.rs"), /<form class="row"\{row\} data-action="\{name\}_filter".*?<\/div>/);
const searchNames = ["sales", "customers", "products", "stock", "godown"];
const searchStub = `{
const esc = (text) => String(text).replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
const held = {}, dates = { from: "", to: "" };
window.__sent = []; window.__inflight = 0;
const list = (name) => {
  const key = name === "sales" ? [dates.from, dates.to, held[name]].join(" ") : held[name] ?? "";
  const rows = Array.from({ length: 60 }, (_, i) => '<div style="height:20px">' + i + "</div>").join("");
  const box = (id) => '<div' + id + ' style="height:120px;overflow:auto" data-list="' + esc(key) + '">' + rows + "</div>";
  return name === "sales" ? '<div id="sales-kpis">k</div><div id="sales-list">' + box("") + "</div>" : box(' id="' + name + '-list"');
};
const search = (name) => ${JSON.stringify(searchRow)}.replaceAll("{name}", name).replaceAll("{}", esc(held[name] ?? "")).replace(/\\{[a-z]*\\}/g, "")
  + (name === "sales" ? '<input id="sales-from" type="date" name="from" value="' + dates.from + '"><input type="date" name="to" value="' + dates.to + '">' : "")
  + "</form>";
const page = () => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Lists" data-subtitle="" data-tab="lists"></template>'
  + '<button id="again" type="button" data-action="again">Again</button>'
  + ${JSON.stringify(searchNames)}.map((name) => search(name) + list(name)).join("");
window.__TAURI__ = { core: { invoke: async (command, args) => {
  if (command === "start") return page();
  window.__inflight++;
  if (args?.terms) window.__sent.push([command, args.terms.q]);
  try {
    await new Promise((done) => setTimeout(done, 350));
    const name = command.match(/^([a-z]+)_filter_live$/)?.[1];
    if (!name) return page();
    held[name] = args.terms.q;
    if (name === "sales") Object.assign(dates, { from: args.terms.from, to: args.terms.to });
    return list(name);
  } finally {
    window.__inflight--;
  }
} } };
}`;

test("a list is searched as it is typed, with nothing typed lost and its place kept", { skip: !browser && "Chrome/Chromium is not installed", timeout: 120000 }, async () => {
  await inChrome(searchStub, async (call, js) => {
    const settled = async (label) => {
      for (let i = 0; i < 100; i++) {
        await sleep(50);
        // Nothing on its way, and nothing typed still waiting for its 250 ms.
        if (await js("window.__inflight === 0") && (await sleep(270), await js("window.__inflight === 0"))) return;
      }
      assert.fail(`still busy: ${label}`);
    };
    for (const name of searchNames) {
      const id = `${name}-search`;
      const scroller = name === "sales" ? "#sales-list > div" : `#${name}-list`;
      const state = () => js(`(() => { const box = document.getElementById("${id}"), list = document.querySelector("${scroller}");
        return { text: box.value, caret: box.selectionStart, focused: document.activeElement === box, top: list.scrollTop, shows: list.dataset.list.trim() }; })()`);
      const scrollTo = (top) => js(`document.querySelector("${scroller}").scrollTop = ${top}; 1`);

      // Typed on while each answer is on its way: 120 ms a key, 350 ms an answer.
      await js(`window.__sent.length = 0; window.__box = document.getElementById("${id}"); __box.focus(); 1`);
      await scrollTo(400);
      for (const ch of "lime s") await press(call, ch, 120);
      await settled(name);
      assert.deepEqual(await state(), { text: "lime s", caret: 6, focused: true, top: 0, shows: "lime s" }, `${name}: typed`);
      assert.equal(await js(`document.getElementById("${id}") === __box`), true, `${name}: never drawn again while typed in`);

      // In the middle of the word: the caret stays there.
      await js("__box.setSelectionRange(2, 2); 1");
      for (const ch of "xy") await press(call, ch, 300);
      await settled(name);
      assert.deepEqual(await state(), { text: "lixyme s", caret: 4, focused: true, top: 0, shows: "lixyme s" }, `${name}: the caret`);

      // The rest once for each shape of list: Sales, and the others' one.
      if (!["sales", "customers"].includes(name)) continue;

      // The same search drawn again keeps its place; what is typed while a page comes is kept.
      await scrollTo(260);
      await js('document.getElementById("again").click(); 1');
      await sleep(120);
      await js(`__box.focus(); __box.setSelectionRange(8, 8); 1`);
      await settled(name);
      assert.equal((await state()).top, 260, `${name}: the same search keeps its place`);
      await js(`document.getElementById("again").click(); document.getElementById("${id}").focus(); 1`);
      await press(call, "z", 0);
      await settled(name);
      const late = await state();
      assert.deepEqual([late.text.replace("z", ""), late.text.length, late.focused, late.shows], ["lixyme s", 9, true, late.text], `${name}: typed as a page came`);
      assert.equal(late.top, 0, `${name}: another search starts at its top`);

      // A word composed with an input method is written once, and Enter sends nothing.
      await js(`window.__box = document.getElementById("${id}"); __box.value = ""; __box.focus(); 1`);
      for (const text of ["n", "na", "nam", "nama", "namas"]) {
        await call("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
        await sleep(300);
      }
      await call("Input.insertText", { text: "नमस्ते" });
      await settled(name);
      assert.equal((await state()).text, "नमस्ते", `${name}: composed`);
      assert.equal((await state()).shows, "नमस्ते", `${name}: found by the word`);
      for (const type of ["keyDown", "keyUp"]) {
        await call("Input.dispatchKeyEvent", { type, key: "Enter", code: "Enter", text: type === "keyDown" ? "\r" : undefined, windowsVirtualKeyCode: 13 });
      }
      await settled(name);
      const sent = await js("window.__sent");
      assert.ok(sent.length > 4 && sent.every(([command]) => command === `${name}_filter_live`), JSON.stringify(sent));
    }

    // A changed date filters at once, with the search as it is.
    await js(`(() => { const from = document.getElementById("sales-from"); from.value = "2026-12-01"; from.dispatchEvent(new Event("input", { bubbles: true })); })()`);
    await settled("a date");
    assert.equal(await js('document.querySelector("#sales-list > div").dataset.list'), "2026-12-01  नमस्ते");
    assert.equal(await js('document.getElementById("sales-from").value'), "2026-12-01");
  });
});

// The price comparison's cell, as Rust writes it: a form of its own that goes when it is left. The
// answer, after 350 ms, draws every cell of the row again.
const priceCell = tag(read("src/views/compare.rs"), /<form id="\{id\}-form".*?<\/form>/);
const priceStub = `{
const held = ["69", "72"];
window.__sent = []; window.__inflight = 0;
const cell = (n) => ${JSON.stringify(priceCell)}.replaceAll("{id}", "price-1-" + n).replaceAll("{index}", n)
  .replaceAll("{rate}", held[n]).replace("{cheapest}", "").replace('value="{}"', 'value="1"').replaceAll("{}", "x");
const said = (text) => '<div id="compare-said">' + text + "</div>";
const page = (open) => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Suppliers" data-subtitle="" data-tab="suppliers"></template>'
  + (open ? '<template id="screen-modal"><div class="modal"><h3>Prices<button id="close" class="x" type="button" data-action="compare_close" data-drop>×</button></h3><div class="body">'
    + said("") + cell(0) + cell(1) + "</div></div></template>" : "");
window.__TAURI__ = { core: { invoke: async (command, args) => {
  if (command === "start") return page(true);
  window.__inflight++;
  try {
    await new Promise((done) => setTimeout(done, 350));
    if (command === "compare_close") { window.__sent.push(["closed"]); return page(false); }
    const n = "s0" in args.terms ? 0 : 1;
    const typed = args.terms["s" + n];
    window.__sent.push([n, typed, args.terms["was_s" + n]]);
    if (!/^[0-9.]*$/.test(typed)) throw "FIELD\\tprice-1-" + n + "\\tLime — Depot: enter exact rupees";
    held[n] = typed;
    return said("Lime — " + n + " saved") + cell(0) + cell(1);
  } finally {
    window.__inflight--;
  }
} } };
}`;

test("a price is saved when its box is left, beside one still typed in, and a refused one stays", { skip: !browser && "Chrome/Chromium is not installed", timeout: 60000 }, async () => {
  await inChrome(priceStub, async (call, js) => {
    const settled = async () => {
      for (let i = 0; i < 60; i++) {
        await sleep(60);
        if (await js("window.__inflight === 0")) return;
      }
      assert.fail("still busy");
    };
    const key = async (name, code) => {
      const text = name === "Enter" ? "\r" : undefined;
      for (const type of ["keyDown", "keyUp"]) {
        await call("Input.dispatchKeyEvent", { type, key: name, code: name, text: type === "keyDown" ? text : undefined, windowsVirtualKeyCode: code });
      }
    };
    const enter = (n) => js(`(() => { const box = document.getElementById("price-1-${n}"); box.focus(); box.select(); return 1; })()`);
    const type = async (text) => { for (const ch of text) await press(call, ch, 90); };
    const boxes = () => js('[0, 1].map((n) => { const box = document.getElementById("price-1-" + n); return [box.value, box.getAttribute("aria-invalid")]; })');
    const sent = () => js("window.__sent.splice(0)");

    // Nothing goes while a price is typed; the next box is typed in as the first is saved.
    await enter(0);
    await type("43.1");
    await sleep(500);
    assert.deepEqual(await sent(), [], "not while it is typed");
    await key("Tab", 9);
    assert.equal(await js("document.activeElement.id"), "price-1-1");
    await type("4455");
    await settled();
    assert.deepEqual(await sent(), [[0, "43.1", "69"]]);
    assert.deepEqual(await boxes(), [["43.1", null], ["4455", null]], "what is typed beside it stays");
    assert.equal(await js('document.getElementById("compare-said").textContent'), "Lime — 0 saved");
    assert.equal(await js("document.activeElement.id"), "price-1-1");
    await key("Enter", 13);
    await settled();
    assert.deepEqual(await sent(), [[1, "4455", "72"]], "Enter saves it too");

    // Left as it was: nothing goes.
    await enter(0);
    await key("Tab", 9);
    await settled();
    assert.deepEqual(await sent(), []);

    // A refused price keeps its text and is marked; written right, it is saved.
    await enter(0);
    await type("4x");
    await key("Tab", 9);
    await settled();
    assert.deepEqual(await boxes(), [["4x", "true"], ["4455", null]]);
    assert.match(await js('document.getElementById("toasts").textContent'), /Lime — Depot: enter exact rupees/);
    await sent();
    await enter(0);
    await type("44");
    await key("Tab", 9);
    await settled();
    assert.deepEqual(await sent(), [[0, "44", "43.1"]]);
    assert.deepEqual(await boxes(), [["44", null], ["4455", null]]);

    // × straight from the box: a price refused only now is told before the dialog goes.
    await enter(1);
    await type("5x");
    const click = async () => {
      const at = await js('(() => { const box = document.getElementById("close").getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; })()');
      for (const type of ["mousePressed", "mouseReleased"]) await call("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
      await settled();
      await sleep(100);
    };
    await click();
    assert.ok(!(await sent()).some(([what]) => what === "closed"), "told first");
    assert.deepEqual((await boxes())[1], ["5x", "true"]);
    await click();
    assert.deepEqual((await sent()).at(-1), ["closed"], "then it closes");
    assert.equal(await js('document.getElementById("overlay").classList.contains("show")'), false);
  });
});

// New Bill's blank row as Rust writes it: its number, then in turn whether it is let go, the item
// text, the pick, the focus, the product, the list and the quantity.
const blankRow = tag(bill, /<form id="bill-item-\{n\}".*?<\/form>/);
// Items 1, 2 and 6 in Chrome with real keys and slowed replies (600-700 ms).
const slowParityStub = `
window.__delay = 650;
window.__state = {
  bill: { unit: "Packet", rate: "60.00", qty: "1", loading: "0", rowProduct: "1", rows: [{ n: 1, item: "", quantity: "" }] },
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
const blankRow = ({ n, item, quantity, leaving }) => {
  const list = '<button type="button" data-search-open>Browse</button><div class="autolist" id="bill-item-list-{n}"></div>';
  const values = [leaving ? " data-leaving" : "", esc(item), "", "", "", list, esc(quantity)];
  return ${JSON.stringify(blankRow)}.replace(/\\{\\}/g, () => values.shift()).replaceAll("{n}", n);
};
const billBody = () => {
  const s = window.__state.bill;
  return '<div id="bill-body">'
    + '<form class="bill-line" data-action="bill_quantity" data-payload="terms" data-line="1" data-product="' + s.rowProduct + '" data-live="bill_live" data-target="bill-body">'
    + '<input type="hidden" name="line" value="1">'
    + '<select id="bill-unit-1" name="unit"><option value="Packet"' + (s.unit === "Packet" ? " selected" : "") + '>Packet</option><option value="Piece"' + (s.unit === "Piece" ? " selected" : "") + '>Piece</option></select>'
    + '<input id="bill-rate-1" name="rate" inputmode="decimal" value="' + esc(s.rate) + '" data-select>'
    + '<input id="bill-qty-1" name="qty" inputmode="decimal" value="' + esc(s.qty) + '" data-select>'
    + '</form>'
    + s.rows.map(blankRow).join("")
    + '<input id="bill-loading" form="bill-header" name="loading" inputmode="decimal" value="' + esc(s.loading) + '">'
    + '</div>';
};
const billPage = () => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="New Bill" data-subtitle="" data-tab="bill"></template>'
  + '<form id="bill-header" data-action="bill_header" data-payload="header" data-live="bill_header_live" data-target="bill-body" data-flush>'
  + '<input id="bill-customer" name="customer_q" value="Buyer">'
  + '<button id="bill-save" type="submit" name="intent" value="save">Save</button>'
  + '</form><span id="bill-status">UNSAVED</span>'
  + billBody();
// As Rust: a saved bill's blank rows are drawn once more, marked, for the page to keep the one
// typed in meanwhile; a row typed in is held again.
const savedPage = () => {
  const s = window.__state.bill;
  for (const row of s.rows) row.leaving = !row.item && !row.quantity;
  const html = billPage();
  s.rows = s.rows.filter((row) => !row.leaving);
  return html;
};
const rowTyped = ({ row, product_q: item, quantity }) => {
  const s = window.__state.bill;
  s.rows = [...s.rows.filter(({ n }) => n !== Number(row)), { n: Number(row), item, quantity }].sort((a, b) => a.n - b.n);
  return '<span id="bill-status">UNSAVED</span>';
};
const editParts = () => {
  const s = window.__state.edit;
  return '<div id="edit-note"></div>'
    + '<div id="edit-items">'
    + '<select id="edit-unit-0" name="unit_0"><option value="Packet"' + (s.unit === "Packet" ? " selected" : "") + '>Packet</option><option value="Piece"' + (s.unit === "Piece" ? " selected" : "") + '>Piece</option></select>'
    + '<input id="edit-rate-0" name="rate_0" inputmode="decimal" value="' + esc(s.rate) + '" data-select>'
    + '<input id="edit-qty-0" name="qty_0" inputmode="decimal" value="' + esc(s.qty) + '" data-select>'
    + '<div class="autobox"><input id="edit-item-q" name="add_q" data-search="sale_edit_item_search" aria-controls="edit-item-list" value="" data-keep><button type="button" data-search-open>Browse</button><div class="autolist" id="edit-item-list"></div></div>'
    + '<input id="edit-add-qty" name="add_qty" inputmode="decimal" value="1" data-keep>'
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
      return savedPage();
    }
    if (command === "bill_row_typed") return rowTyped(args.line);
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
    await js('document.getElementById("bill-item-q-1").focus()');
    await typeText("Synthetic", 80);
    await selectAll("bill-item-qty-1");
    await typeText("6", 60);
    await until(`window.__done > ${mark} && window.__inflight === 0`, "New Bill loading reply");
    assert.deepEqual([await val("bill-loading"), await val("bill-item-q-1"), await val("bill-item-qty-1")], ["2", "Synthetic", "6"], "New Bill item & qty kept");
    await until('window.__state.bill.rows[0]?.quantity === "6"', "the row sent to Rust");
    assert.deepEqual(await js("window.__state.bill.rows"), [{ n: 1, item: "Synthetic", quantity: "6" }], "held for the next page");

    // Item 6: typing after pressing Save before slow new page returns (same row kept, different row skipped).
    await reset();
    mark = await done();
    await js('document.getElementById("bill-save").click()');
    await until('window.__inflight > 0', "Save in flight");
    await selectAll("bill-item-q-1");
    await typeText("Lime", 30);
    await until(`window.__done > ${mark} && window.__inflight === 0 && Boolean(document.querySelector("#bill-item-list-1.show button"))`, "Save reply and reopened list");
    assert.equal(await val("bill-item-q-1"), "Lime", "typed after press kept on same form");
    assert.equal(await js('Boolean(document.querySelector("#bill-item-list-1.show button"))'), true, "search list reopened");
    await until('window.__state.bill.rows[0]?.item === "Lime"', "the row held again");

    // A suggestion list opens when its box is entered, not when the page puts the focus back in it.
    await reset();
    const listOpen = 'Boolean(document.querySelector("#bill-item-list-1.show button"))';
    await js('document.getElementById("bill-item-q-1").focus()');
    await until(listOpen, "the list on entering the box");
    for (const type of ["keyDown", "keyUp"]) await call("Input.dispatchKeyEvent", { type, key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    assert.equal(await js(listOpen), false, "closed with Esc");
    mark = await done();
    await js('(() => { window.__old = document.activeElement; const e = document.getElementById("bill-loading"); e.value = "3"; e.dispatchEvent(new Event("input", { bubbles: true })); })()');
    await until(`window.__done > ${mark} && window.__inflight === 0`, "a reply that draws the box again");
    await sleep(100);
    assert.deepEqual(await js('[document.activeElement.id, document.activeElement === window.__old]'), ["bill-item-q-1", false], "the focus is back in the new box");
    assert.equal(await js(listOpen), false, "and its list stays closed");

    // A row nothing was typed in goes with the save.
    await reset();
    mark = await done();
    await js('document.getElementById("bill-save").click()');
    await until(`window.__done > ${mark} && window.__inflight === 0 && !document.querySelector("[data-leaving]")`, "Save reply");
    assert.equal(await js('document.querySelectorAll("form[id^=bill-item-]").length'), 0, "no blank row on a saved bill");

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
