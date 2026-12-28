// Real key presses (DevTools protocol) into the app's own customer forms and Receive Payment,
// built from the views' format strings, with this tree's glue.js and a stubbed Rust side that
// records each call and draws the page again as the app would. The HTML's boxes are in no form,
// so Enter presses nothing (L7211-7318, L5860-5965); Alt+N over a dialog keeps it and what was
// typed; a picked customer keeps the focus and an amount typed before a slow reply lands.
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
const raw = (src, re) => {
  const found = src.match(re);
  assert.ok(found, `markup not found: ${re}`);
  return found[1];
};
// A Rust format string: named placeholders from `named`, the `{}` ones in order from `values`.
const format = (html, named, values = []) => {
  let next = 0;
  return html.replace(/\{([a-z_]*)\}/g, (_, key) => (key ? named[key] ?? "" : values[next++] ?? ""));
};

const customers = read("src/views/customers.rs");
const receipt = read("src/views/receipt.rs");
const widgets = read("src/views/widgets.rs");
const forms = [...customers.matchAll(/r#"(<form data-action="customer_save"[^]*?<\/form>)"#/g)].map((m) => m[1]);
const ownerForm = forms.find((form) => form.includes('name="opening"'));
const managerForm = forms.find((form) => !form.includes('name="opening"'));
const deleteButton = raw(customers, /let delete = if form\.id\.is_some\(\) \{\s*r#"(.*?)"#/s);
const payForm = raw(receipt, /r#"(<form data-action="receipt_save"[^]*?<\/form>)"#/);
const modal = raw(widgets, /r#"(<template id="screen-modal">[^]*?<\/template>)"#/);
const question = raw(widgets, /const DISCARD_QUESTION: &str = r#"([^]*?)"#;/);
const popup = raw(widgets.slice(widgets.indexOf("fn search_popup(")), /r#"([^]*?)"#/);
const optionRow = raw(widgets.slice(widgets.indexOf("fn search_options(")), /r#"(<div role="option"[^]*?)"#,/);
const pickIntent = raw(receipt.slice(receipt.indexOf("fn receipt_customer_options(")), /submit: (None|Some\("[a-z]+"\))/);
const altButton = raw(read("src/views/nav.rs"), /r#"(<button type="button" hidden data-alt-key="n"[^]*?)"#/);

const shell = '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Dialogs" data-subtitle="" data-tab="counter"></template>'
  + format(altButton, {}, ["counter"]);
const dialog = (title, close, guard, body) =>
  format(modal, { title, close, guard: ` data-guard="${guard}"`, icon: "👤", body, question });
const owner = (id, values) => dialog(id ? "Edit Customer" : "Add Customer", "customer_close", "customer",
  format(ownerForm, { delete: id ? deleteButton : "", save: "" }, [id, ...values]));
const manager = (id, values) => dialog(id ? "Edit Customer" : "Add Customer", "customer_close", "customer",
  format(managerForm, { readonly: id ? " readonly" : "" }, [id, ...values]));
// Receive Payment as the app draws it from what the form sent (%name% for each field).
const payment = dialog("Receive Payment", "receipt_close", "payment", format(payForm, { save: "" }, [
  "counter", "%customer_q%", "%customer%", format(popup, { id: "receipt-customer-list", subject: "Customer" }),
  '<div class="help" id="receipt-balance">%balance%</div>', "%amount%", "<option selected>Cash</option>",
  "<option>Online</option>", "%date%", "%note%",
]));
const submit = pickIntent === "None" ? "" : ` data-submit="${pickIntent.slice(6, -2)}"`;
const option = format(optionRow, { submit, sub: "<small>₹70 due</small>" },
  ["Ravi Stores, ₹70 due", "customer=c1&amp;customer_q=Ravi%20Stores", "Ravi Stores"]);
const balance = 'Current balance: <b class="neg">₹70</b>';
// A Dashboard scrolled down, with its Profit card and a debtor's name; what a tap on either opens.
const dashboard = read("src/views/dashboard.rs");
const card = format(raw(dashboard, /r#"(<\{tag\} class="stat\{tap\}">[^]*?<\/\{tag\}>)"#/), {
  tag: "button", tap: ' tapme" type="button" data-action="dash_detail" data-q="profit', label: "Profit",
  private: "priv", value: "₹175", delta: "",
}, ["41% margin"]);
const debtor = format(raw(dashboard, /r#"(<button class="list-link" type="button" data-action="customer_open" data-id="\{\}" data-from="dashboard">\{\}<\/button>)"#/),
  {}, ["c1", "Ravi Stores"]);
const board = shell.replace('data-tab="counter"', 'data-tab="dashboard"')
  + '<template id="screen-theme" data-theme="light" data-privacy="%privacy%"></template>'
  + '<style>#view{height:600px;overflow:auto}body.privon .priv{filter:blur(8px)}</style>'
  + `<div style="height:900px"></div>${card}<p>${debtor} <b class="priv" id="due">₹70</b></p><div style="height:2000px"></div>`;
const opened = (title) => format(modal, { title, close: "dash_detail_close", guard: "", icon: "", body: "", question: "" });
const dashAnswer = `${JSON.stringify(board)}.replace("%privacy%", window.__privacy ?? "on")
  + ({ dash_detail: ${JSON.stringify(opened("Profit Breakdown"))}, customer_open: ${JSON.stringify(opened("Ravi Stores"))} }[command] ?? "")`;

const stub = (first) => `window.__calls = []; window.__delay = 30;
const shell = ${JSON.stringify(shell)};
const payment = ${JSON.stringify(payment)};
const draw = (t) => shell + payment.replace(/%(\\w+)%/g, (_, name) => t[name] ?? "");
const wait = () => new Promise((done) => setTimeout(done, window.__delay));
window.__TAURI__ = { core: { invoke: async (command, args) => {
  const terms = args?.terms || {};
  window.__calls.push(command + (terms.intent ? ":" + terms.intent : ""));
  if (command === "receipt_customer_search") return ${JSON.stringify(option)};
  if (command === "receipt_live") { await wait(); return '<div class="help" id="receipt-balance">${balance}</div>'; }
  if (command === "receipt_save") { await wait(); return draw({ ...terms, balance: ${JSON.stringify(balance)} }); }
  if (/_live$|_search$/.test(command)) return "";
  return ${first};
} } };`;

test("Enter presses nothing in the customer forms and Receive Payment, Alt+N keeps a dialog, a pick keeps the focus, a double click saves once, a masked amount opens nothing", { skip: !browser && "Chrome/Chromium is not installed", timeout: 300000 }, async () => {
  assert.ok(ownerForm && managerForm, "the Owner's and the Manager's customer forms");
  const dir = mkdtempSync(join(tmpdir(), "alm-dialogs-"));
  const pages = {};
  // `first` is what the page's other commands answer (start, bill_new): the screen it opens on.
  const page = (name, first) => {
    const file = join(dir, `${name}.html`);
    writeFileSync(file, read("ui/index.html").replace(/<link rel="stylesheet" href="(?:alm|app)\.css">/g, "")
      .replace('<script src="glue.js"></script>', () => `<script>${stub(first).replaceAll("</", "<\\/")}</script><script>${read("ui/glue.js")}</script>`));
    pages[name] = pathToFileURL(file).href;
  };
  const over = (html) => `shell + ${JSON.stringify(html)}`;
  page("ownerEdit", over(owner("c1", ["Ravi Stores", "98765", "0", "Lane 1", "Town", "", ""])));
  page("ownerAdd", over(owner("", ["", "", "0", "", "", "", ""])));
  page("managerEdit", over(manager("c1", ["Ravi Stores", "98765", "Lane 1", "Town"])));
  page("managerAdd", over(manager("", ["", "", "", ""])));
  page("payment", 'draw({ date: "2026-12-27" })');
  page("plain", "shell");
  page("dashboard", dashAnswer);
  const chrome = spawn(browser, ["--headless=new", "--disable-gpu", "--disable-background-networking", "--disable-sync",
    "--no-first-run", "--no-default-browser-check", "--disable-component-update",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1", "--remote-debugging-port=0",
    `--user-data-dir=${join(dir, "profile")}`, "--window-size=1280,1400", pages.plain], { stdio: "ignore" });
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
    const type = async (text, gap = 90) => {
      for (const ch of text) {
        const code = ch.toUpperCase().charCodeAt(0);
        await call("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch, unmodifiedText: ch, windowsVirtualKeyCode: code });
        await call("Input.dispatchKeyEvent", { type: "keyUp", key: ch, windowsVirtualKeyCode: code });
        await sleep(gap);
      }
    };
    const press = async (key, code, extra = {}) => {
      await call("Input.dispatchKeyEvent", { type: extra.text ? "keyDown" : "rawKeyDown", key, code: extra.code ?? key, windowsVirtualKeyCode: code, ...extra });
      await call("Input.dispatchKeyEvent", { type: "keyUp", key, code: extra.code ?? key, windowsVirtualKeyCode: code, modifiers: extra.modifiers ?? 0 });
    };
    const open = async (name) => {
      await call("Page.navigate", { url: pages[name] });
      await sleep(900);
    };
    const calls = () => js("window.__calls");
    const value = (name) => js(`document.querySelector('.modal [name="${name}"]').value`);
    const focused = () => js("document.activeElement.name || document.activeElement.getAttribute('aria-label') || document.activeElement.tagName");
    const shown = (title) => js(`Boolean(document.querySelector('.modal[aria-label="${title}"]'))`);
    await call("Page.bringToFront");

    // Point 1: Enter in every box of either role's form, adding or editing, and of Receive Payment.
    for (const [name, title, boxes] of [
      ["ownerEdit", "Edit Customer", ["name", "mobile", "opening", "addr1", "addr2", "gstin"]],
      ["ownerAdd", "Add Customer", ["name", "opening", "gstin"]],
      ["managerEdit", "Edit Customer", ["mobile", "addr1", "addr2"]],
      ["managerAdd", "Add Customer", ["name", "mobile"]],
      ["payment", "Receive Payment", ["amount", "note", "date", "mode", "customer_q"]],
    ]) {
      for (const box of boxes) {
        await open(name);
        await js(`window.__calls = []; document.querySelector('.modal [name="${box}"]').focus(); 1`);
        await type("7");
        await press("Enter", 13, { text: "\r" });
        await sleep(500);
        const sent = (await calls()).filter((command) => /^(customer_save|receipt_save)/.test(command));
        assert.deepEqual(sent, [], `${name}: Enter in ${box} sends nothing`);
        assert.ok(await shown(title), `${name}: the dialog stays after Enter in ${box}`);
      }
    }

    // Point 2: Alt+N, and a Mac's Option+N (which types "˜"), over Receive Payment with 500 typed.
    await open("plain");
    await press("n", 78, { code: "KeyN", modifiers: 1 });
    await sleep(500);
    assert.ok((await calls()).includes("bill_new"), "without a dialog Alt+N starts a bill");
    await open("payment");
    await js(`window.__calls = []; document.querySelector('.modal [name="amount"]').focus(); 1`);
    await type("500");
    await press("n", 78, { code: "KeyN", modifiers: 1 });
    await press("˜", 78, { code: "KeyN", modifiers: 1, text: "˜", unmodifiedText: "n" });
    await sleep(500);
    assert.ok(!(await calls()).includes("bill_new"), "Alt+N over a dialog sends nothing");
    assert.ok(await shown("Receive Payment"));
    assert.equal(await value("amount"), "500", "what was typed stays, and no ˜ is typed");

    // Point 3: a customer picked with the keyboard, then Tab to the amount, with a quick reply and
    // with one slower than the typing.
    for (const delay of [30, 900]) {
      await open("payment");
      await js(`window.__calls = []; window.__delay = ${delay}; document.querySelector('.modal [name="customer_q"]').focus(); 1`);
      await type("Ra");
      await sleep(500);
      await press("ArrowDown", 40);
      await sleep(80);
      await press("Enter", 13, { text: "\r" });
      await sleep(150);
      assert.equal(await focused(), "customer_q", `${delay} ms: the focus stays in the customer box`);
      assert.equal(await value("customer"), "c1");
      assert.equal(await value("customer_q"), "Ravi Stores");
      await press("Tab", 9);
      await press("Tab", 9);
      assert.equal(await focused(), "amount", `${delay} ms: Tab goes on to the amount`);
      await type("1500");
      await sleep(Math.min(delay + 300, 500));
      let balanceShown = false;
      const deadline = Date.now() + 5000;
      while (Date.now() < deadline) {
        balanceShown = await js("Boolean(document.getElementById('receipt-balance')?.textContent?.includes('₹70'))");
        if (balanceShown) break;
        await sleep(50);
      }
      assert.equal(await value("amount"), "1500", `${delay} ms: the amount typed meanwhile stays`);
      assert.equal(await value("customer"), "c1");
      assert.ok(await shown("Receive Payment"));
      assert.ok(balanceShown, "the balance line");
      const sent = await calls();
      assert.ok(sent.includes("receipt_live") && !sent.some((c) => c.startsWith("receipt_save")), `${delay} ms: ${sent}`);
    }

    const tap = async (selector, times = 1) => {
      const [x, y] = await js(`(() => { const r = document.querySelector('${selector}').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
      for (let clickCount = 1; clickCount <= times; clickCount++) {
        for (const kind of ["mousePressed", "mouseReleased"]) {
          await call("Input.dispatchMouseEvent", { type: kind, x, y, button: "left", clickCount });
        }
      }
      await sleep(200);
    };

    // A double click on Save Payment, answered slowly: one payment. Pressed again later, another.
    await open("payment");
    await js(`window.__calls = []; window.__delay = 600; document.querySelector('.modal [name="amount"]').focus(); 1`);
    await type("500");
    await sleep(1000);
    const saved = async () => (await calls()).filter((c) => c.startsWith("receipt_save"));
    await tap(".modal button[data-once]", 2);
    await sleep(1200);
    assert.deepEqual(await saved(), ["receipt_save:save"], "the second press of a double click saves nothing");
    await tap(".modal button[data-once]");
    await sleep(1000);
    assert.equal((await saved()).length, 2, "after the answer the button saves again");

    // Over a scrolled Dashboard with the amounts masked, a tap on one shows that one and the next
    // hides it; the card opens from beside it, and a dialog closes back to the same place.
    const revealed = () => js("[...document.querySelectorAll('.priv')].map((e) => e.classList.contains('reveal'))");
    const place = () => js("document.getElementById('view').scrollTop");
    await open("dashboard");
    await js("window.__calls = []; document.getElementById('view').scrollTop = 700; 1");
    await tap(".stat .priv");
    assert.deepEqual(await revealed(), [true, false], "the amount tapped, and no other");
    await tap(".stat .priv");
    assert.deepEqual(await revealed(), [false, false]);
    assert.deepEqual(await calls(), [], "neither tap opens the card");
    await tap("#due");
    await tap(".stat .sl");
    assert.deepEqual(await calls(), ["dash_detail"]);
    assert.ok(await shown("Profit Breakdown"));
    assert.equal(await place(), 700, "the screen under the dialog stays where it was");
    assert.deepEqual(await revealed(), [false, false], "a page drawn again masks them all");
    await tap(".modal .x");
    await tap(".list-link");
    assert.ok(await shown("Ravi Stores"));
    await tap(".modal .x");
    assert.deepEqual(await calls(), ["dash_detail", "dash_detail_close", "customer_open", "dash_detail_close"]);
    assert.ok(!(await shown("Ravi Stores")));
    assert.equal(await place(), 700, "the ledger closes back to the same place");
    await js("window.__privacy = 'off'; 1");
    await tap(".list-link");
    await tap(".modal .x");
    await tap(".stat .priv");
    assert.ok(await shown("Profit Breakdown"), "with the figures shown the amount opens its card");
  } finally {
    socket?.close();
    chrome.kill();
    await sleep(500);
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
});
