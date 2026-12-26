// Esc as a browser sends it, to whatever holds the focus: the page body when opening a dialog has
// removed the button that was pressed. The HTML listens on document (L1599). Loads index.html,
// the CSS and glue.js from this tree in headless Chrome with a stubbed Rust side.
const assert = require("node:assert/strict");
const { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { spawnSync } = require("node:child_process");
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

const question = read("src/views/widgets.rs").match(/const DISCARD_QUESTION: &str = r#"([\s\S]*?)"#;/)[1];
const nav = '<template id="screen-nav" data-title="Suppliers" data-subtitle=""><button class="navitem" type="button">Nav</button></template>';
const list = nav + '<button id="open" class="btn" type="button" data-action="supplier_edit" data-id="new">Add Supplier</button>';
const dialog = list + '<template id="screen-modal"><div class="modal" role="dialog" aria-modal="true" aria-label="Add Supplier" data-guard="supplier"><h3>Add Supplier<button class="x" type="button" aria-label="Close" data-action="supplier_close">x</button></h3><div class="body"><form data-action="supplier_save" data-payload="terms"><input class="inp" id="name" name="name" value=""></form></div>' + question + "</div></template>";

const measure = `
(async () => {
  const log = {};
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const state = () => ({
    focus: !document.activeElement || document.activeElement === document.body ? "body" : document.activeElement.id,
    open: document.getElementById("overlay").classList.contains("show"),
    asking: Boolean(document.querySelector("#modalmount > [data-discard-question]")),
  });
  const esc = async () => {
    (document.activeElement || document.body).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    await wait(30);
  };
  const press = async () => { const b = document.getElementById("open"); b.focus(); b.click(); await wait(30); };
  await wait(50);
  await press();
  log.opened = state();
  await esc();
  log.escNothingTyped = state();
  await press();
  const box = document.getElementById("name");
  box.focus(); box.value = "Depot"; box.dispatchEvent(new Event("input", { bubbles: true }));
  box.blur();
  await wait(30);
  await esc();
  log.escTyped = state();
  await esc();
  log.escOnQuestion = state();
  // Android's Back key takes the same path, with nothing focused too.
  document.querySelector("#modalmount .modal .x").click();
  await wait(30);
  await press();
  log.backAnswer = window.almBack();
  await wait(30);
  log.backNothingTyped = state();
  await press();
  const again = document.getElementById("name");
  again.focus(); again.value = "Depot"; again.dispatchEvent(new Event("input", { bubbles: true }));
  again.blur();
  await wait(30);
  window.almBack();
  await wait(30);
  log.backTyped = state();
  document.getElementById("results").textContent = btoa(JSON.stringify(log));
})();`;

test("Esc and Back close a dialog with nothing focused, and ask once something is typed", { skip: !browser && "Chrome/Chromium is not installed" }, () => {
  const dir = mkdtempSync(join(tmpdir(), "alm-esc-"));
  try {
    const stub = `<script>window.__TAURI__ = { core: { invoke: async (c) => c === "supplier_edit" ? ${JSON.stringify(dialog).replaceAll("</", "<\\/")} : ${JSON.stringify(list).replaceAll("</", "<\\/")} } };</script>`;
    const page = read("ui/index.html")
      .replace(/<link rel="stylesheet" href="(?:alm|app)\.css">/g, "")
      .replace("</head>", () => `<style>${read("ui/alm.css")}\n${read("ui/app.css")}</style></head>`)
      .replace('<script src="glue.js"></script>', () => `${stub}<script>${read("ui/glue.js")}</script><pre id="results"></pre><script>${measure}</script>`);
    const file = join(dir, "page.html");
    writeFileSync(file, page);
    const run = spawnSync(browser, ["--headless=new", "--disable-gpu", "--disable-background-networking", "--disable-sync",
      "--no-first-run", "--no-default-browser-check", "--disable-component-update",
      "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost", `--user-data-dir=${join(dir, "profile")}`,
      "--window-size=1280,800", "--virtual-time-budget=3000", "--dump-dom", pathToFileURL(file).href],
    { encoding: "utf8", timeout: 60000, maxBuffer: 1 << 24 });
    const out = run.stdout?.match(/<pre id="results">([^<]+)<\/pre>/);
    assert.ok(out, "no result: " + (run.error || run.stderr || "").toString().slice(0, 600));
    const log = JSON.parse(Buffer.from(out[1], "base64").toString("utf8"));
    assert.deepEqual(log.opened, { focus: "body", open: true, asking: false }, "the pressed button is gone");
    assert.deepEqual(log.escNothingTyped, { focus: "body", open: false, asking: false }, "Esc closes it");
    assert.deepEqual(log.escTyped, { focus: "body", open: true, asking: true }, "Esc asks first");
    assert.deepEqual(log.escOnQuestion, { focus: "body", open: true, asking: false }, "Esc on the question keeps editing");
    assert.equal(log.backAnswer, true, "Back was taken by the page");
    assert.deepEqual(log.backNothingTyped, { focus: "body", open: false, asking: false }, "Back closes it");
    assert.deepEqual(log.backTyped, { focus: "body", open: true, asking: true }, "Back asks first");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
