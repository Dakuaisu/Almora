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
