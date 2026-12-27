// Print and Save PDF of a saved bill in this tree's index.html, alm.css, app.css and glue.js, with
// a stubbed Rust side that draws the page: the same bill as in the HTML's print window
// (printInvoice, L4442) gives as many PDF pages, and its cells the window's colour, size and
// alignment, in the light and the dark theme.
const assert = require("node:assert/strict");
const { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } = require("node:fs");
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
const ui = join(__dirname, "../ui");
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// A bill of 31 lines in invoiceHTML's shape (L4235-4320): the items table and the totals.
const lines = Array.from({ length: 31 }, (_, i) => `<tr><td>${i + 1}</td><td>Synthetic item ${i + 1}</td>`
  + `<td style="text-align:center">600 ml</td><td class="num">20</td><td class="num">${i + 1}</td>`
  + `<td class="num">&#8377;${20 * (i + 1)}</td></tr>`).join("");
const invoice = '<div class="invoice" style="background:#fff;color:#000;font-family:Arial,sans-serif;padding:26px 30px;width:100%;max-width:720px;margin:0 auto;box-sizing:border-box;border:1.5px solid #334155;border-radius:6px">'
  + "<style>.estbl{border-collapse:collapse}.estbl td,.estbl th{border:1px solid #8b97a8;padding:6px 8px}</style>"
  + '<div style="font-size:26px;font-weight:800;color:#1d4ed8;border-bottom:3px solid #2563eb;padding-bottom:12px">Synthetic Shop</div>'
  + '<table class="estbl" style="width:100%;border-collapse:collapse;font-size:14px"><thead><tr style="background:#eef2fb;color:#000">'
  + '<th style="padding:7px;text-align:left">#</th><th style="padding:7px;text-align:left">Item</th><th style="padding:7px">Pack</th>'
  + `<th style="padding:7px">Rate</th><th style="padding:7px">Pkt</th><th style="padding:7px">Amount</th></tr></thead><tbody>${lines}</tbody></table>`
  + '<div style="display:flex;justify-content:flex-end;margin-top:10px"><table style="font-size:14px;min-width:300px">'
  + '<tr><td style="padding:3px 10px;color:#000">Bill Amount</td><td style="padding:3px 10px;text-align:right;font-weight:700">&#8377;9,920</td></tr>'
  + '<tr><td style="padding:3px 10px;color:#000">Balance Due</td><td style="padding:3px 10px;text-align:right">&#8377;9,920</td></tr></table></div>'
  + '<div style="text-align:center;font-size:11px;margin-top:16px">Thank you</div></div>';
const printWindow = '<html><head><title>Estimate</title><style>.num{text-align:center}table{border-collapse:collapse}@page{margin:0}body{padding:10mm}</style></head>'
  + `<body style="margin:0">${invoice}</body></html>`;
// The saved bill page (views/invoice.rs) as the stub's every answer.
const page = (theme) => '<template id="screen-session" data-account="Owner A" data-authority="" data-dot=""></template>'
  + '<template id="screen-nav" data-title="Estimate" data-subtitle="" data-tab="estimate"></template>'
  + `<template id="screen-theme" data-theme="${theme}" data-privacy="off"></template>`
  + '<div class="help no-print" style="margin-bottom:10px">Estimate (not a tax invoice).</div>'
  + '<div class="row no-print" style="gap:9px;margin-bottom:10px"><button class="btn" type="button" data-action="print" data-title="Estimate-7-Synthetic Customer">Print</button></div>'
  + `<div id="printable">${invoice}</div>`;

const measure = `(() => {
  const style = (element) => {
    const s = getComputedStyle(element);
    return [s.color, s.backgroundColor, s.fontSize, s.textAlign].join(" ");
  };
  const [items, totals] = document.querySelectorAll(".invoice table");
  const head = items.querySelectorAll("th");
  return {
    sheet: [document.documentElement, document.body].map((element) => getComputedStyle(element).backgroundColor),
    cells: [head[1], head[2], items.querySelector("tbody td"), items.querySelector("tbody td.num"),
      totals.querySelector("td"), totals.querySelector("td:last-child")].map(style),
  };
})()`;

test("Print and Save PDF give every page of a long bill, with the HTML's print window's cells, in both themes", { skip: !browser && "Chrome/Chromium is not installed", timeout: 120000 }, async () => {
  const dir = mkdtempSync(join(tmpdir(), "alm-print-"));
  for (const name of ["alm.css", "app.css"]) copyFileSync(join(ui, name), join(dir, name));
  const index = readFileSync(join(ui, "index.html"), "utf8");
  const glue = readFileSync(join(ui, "glue.js"), "utf8");
  writeFileSync(join(dir, "window.html"), printWindow);
  for (const theme of ["light", "dark"]) {
    const stub = `window.__TAURI__ = { core: { invoke: async () => ${JSON.stringify(page(theme))} } };`;
    writeFileSync(join(dir, `${theme}.html`), index.replace('<script src="glue.js"></script>',
      () => `<script>${stub.replaceAll("</", "<\\/")}</script><script>${glue}</script>`));
  }
  const url = (name) => pathToFileURL(join(dir, `${name}.html`)).href;
  const chrome = spawn(browser, ["--headless=new", "--disable-gpu", "--disable-background-networking", "--disable-sync",
    "--no-first-run", "--no-default-browser-check", "--disable-component-update",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1", "--remote-debugging-port=0",
    `--user-data-dir=${join(dir, "profile")}`, "--window-size=1280,900", url("window")], { stdio: "ignore" });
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
      const reply = await call("Runtime.evaluate", { expression, returnByValue: true });
      assert.ok(!reply.result.exceptionDetails, JSON.stringify(reply.result.exceptionDetails));
      return reply.result.result.value;
    };
    const until = async (expression) => {
      for (let i = 0; i < 100; i++) {
        const reply = await call("Runtime.evaluate", { expression, returnByValue: true });
        if (reply.result?.result?.value === true) return;
        await sleep(50);
      }
      assert.fail(`the page never had ${expression}`);
    };
    const seen = {};
    for (const name of ["window", "light", "dark"]) {
      await call("Page.navigate", { url: url(name) });
      if (name === "window") {
        await until('document.readyState === "complete" && Boolean(document.querySelector(".invoice"))');
      } else {
        await until('Boolean(document.querySelector("#view #printable .invoice"))');
        // On screen the app's own styles and theme are there, so the paper's likeness is not
        // for want of them.
        assert.equal(await js("getComputedStyle(document.body).backgroundColor"),
          name === "light" ? "rgb(244, 245, 247)" : "rgb(15, 17, 22)", name);
      }
      await call("Emulation.setEmulatedMedia", { media: "print" });
      const printed = await js(measure);
      await call("Emulation.setEmulatedMedia", { media: "" });
      const pdf = await call("Page.printToPDF", { printBackground: true, preferCSSPageSize: true, paperWidth: 8.27, paperHeight: 11.69 });
      const pages = (Buffer.from(pdf.result.data, "base64").toString("latin1").match(/\/Type\s*\/Page[^s]/g) || []).length;
      seen[name] = { pages, ...printed };
    }
    assert.ok(seen.window.pages >= 2, `the bill is ${seen.window.pages} page(s) in the HTML's window`);
    for (const theme of ["light", "dark"]) assert.deepEqual(seen[theme], seen.window, theme);

    // A toast on the screen must not print on either paper sheet (#paper or #paper-plain).
    for (const plain of [false, true]) {
      const sheetPage = '<template id="screen-nav" data-title="Print" data-subtitle="" data-tab="print"></template>'
        + `<div id="printable"${plain ? ' data-paper="plain"' : ""}>${invoice}</div>`;
      const stub = `window.__TAURI__ = { core: { invoke: async () => ${JSON.stringify(sheetPage)} } };`;
      const file = plain ? "plain.html" : "normal.html";
      writeFileSync(join(dir, file), index.replace('<script src="glue.js"></script>',
        () => `<script>${stub.replaceAll("</", "<\\/")}</script><script>${glue}</script>`));
      await call("Page.navigate", { url: url(plain ? "plain" : "normal") });
      await until('Boolean(document.querySelector("#view #printable .invoice"))');
      const onScreen = await js(`(() => {
        const t = document.createElement("div");
        t.className = "toast warn";
        t.setAttribute("role", "alert");
        t.textContent = "Synthetic warning toast";
        document.getElementById("toasts").append(t);
        return getComputedStyle(document.getElementById("toasts")).display !== "none"
          && t.getClientRects().length > 0;
      })()`);
      assert.equal(onScreen, true, `${file}: toast visible on screen`);
      await call("Emulation.setEmulatedMedia", { media: "print" });
      const onPaper = await js(`(() => {
        const t = document.getElementById("toasts");
        return { display: getComputedStyle(t).display, rects: t.getClientRects().length };
      })()`);
      await call("Emulation.setEmulatedMedia", { media: "" });
      assert.deepEqual(onPaper, { display: "none", rects: 0 }, `${file}: toast hidden on paper`);
    }
  } finally {
    socket?.close();
    chrome.kill();
    await sleep(300);
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
});
