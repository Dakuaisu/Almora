// The page while a new version of the app is installed: it begins by itself once the page shows,
// it can be gone on without, Android's installer gets the file through the bridge, and what the
// installer answers draws a page only when Rust has one to show.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");

const glue = readFileSync(join(__dirname, "../ui/glue.js"), "utf8");
const settled = () => new Promise((resolve) => setImmediate(resolve));
const INSTALLING = "the page of an install";
const SCREEN = "a screen";

// `reply` answers each command; `boxes` are the page's fields.
function harness(reply, { android, boxes = [] } = {}) {
  const calls = [];
  const notes = [];
  const drawn = [];
  let click;
  const view = {
    addEventListener() {},
    querySelectorAll: (selector) => selector === "input, textarea, select" ? boxes : [],
    querySelector: (selector) => {
      const html = drawn.at(-1);
      if (selector === "#screen-nav") return { content: {}, dataset: { tab: html === SCREEN ? "bill" : "" } };
      if (selector === "#screen-session") {
        return { dataset: { account: "a", ...(html === SCREEN ? { sync: "sync_pull" } : {}) } };
      }
      return selector === "#screen-next" && html === INSTALLING
        ? { dataset: { action: "install", command: "update_open" } } : null;
    },
    set innerHTML(html) { drawn.push(html); },
  };
  const plain = () => ({ replaceChildren() {}, dataset: {} });
  const elements = {
    app: { addEventListener(type, listener) { if (type === "click") click = listener; } },
    view,
    nav: plain(),
    "top-actions": plain(),
    toasts: { append(node) { notes.push(node.textContent); } },
    ttl: {},
    tsub: {},
    bizline: {},
  };
  const invoke = async (command, args) => {
    calls.push([command, args === undefined ? undefined : JSON.parse(JSON.stringify(args))]);
    return reply(command, args);
  };
  const window = { __TAURI__: { core: { invoke } }, AlmAndroid: android };
  runInNewContext(glue, {
    document: {
      title: "ALM",
      addEventListener() {},
      querySelectorAll: () => [],
      getElementById: (id) => elements[id] ?? null,
      createElement: () => ({ setAttribute() {}, remove() {} }),
    },
    navigator: {},
    window,
    setTimeout: (fn, delay) => {
      const timer = setTimeout(fn, delay);
      timer.unref?.();
      return timer;
    },
    clearTimeout,
  });
  return {
    calls, notes, drawn, window,
    names: () => calls.map(([command]) => command),
    click: (dataset) => click({
      target: { closest: (selector) => selector.includes("data-action") ? { dataset } : null },
    }),
  };
}

test("an install begins once its page shows, and a page that comes back is drawn and synced", async () => {
  let finish;
  const h = harness((command) => {
    if (command === "start") return INSTALLING;
    if (command === "update_open") return new Promise((resolve) => { finish = resolve; });
    return null;
  });
  await settled();
  assert.deepEqual(h.names(), ["start", "update_open"]);
  assert.deepEqual(h.drawn, [INSTALLING], "nothing is synced or drawn meanwhile");
  finish(SCREEN);
  await settled();
  assert.deepEqual(h.drawn, [INSTALLING, SCREEN]);
  assert.deepEqual(h.names(), ["start", "update_open", "sync_pull"]);
});

test("the button to go on without it answers while the install is asked for", async () => {
  let finish;
  const h = harness((command) => {
    if (command === "start") return INSTALLING;
    if (command === "update_open") return new Promise((resolve) => { finish = resolve; });
    return command === "update_done" ? SCREEN : null;
  });
  await settled();
  h.click({ action: "install", command: "update_done", q: "later" });
  await settled();
  assert.deepEqual(h.calls[2], ["update_done", { q: "later" }]);
  assert.deepEqual(h.drawn, [INSTALLING, SCREEN]);
  finish("");
  await settled();
  assert.deepEqual(h.drawn, [INSTALLING, SCREEN], "an empty answer leaves the screen in use");
});

test("Android's installer gets the checked file and its answer goes to Rust", async () => {
  for (const [out, asked] of [["INSTALL\task", true], ["INSTALL\t", false]]) {
    const installs = [];
    const h = harness((command) => {
      if (command === "start") return INSTALLING;
      if (command === "update_open") return out;
      return command === "update_done" ? SCREEN : null;
    }, { android: { install: (ask) => installs.push(ask) } });
    await settled();
    assert.deepEqual(installs, [asked]);
    assert.deepEqual(h.drawn, [INSTALLING], "the page waits for the installer");
    h.window.almInstalled("declined");
    await settled();
    assert.deepEqual(h.calls[2], ["update_done", { q: "declined" }]);
    assert.deepEqual(h.drawn, [INSTALLING, SCREEN]);
  }
});

test("a refused install is told and the page stays", async () => {
  const h = harness((command) => {
    if (command === "start") return INSTALLING;
    throw new Error("Refused.");
  });
  await settled();
  assert.deepEqual(h.notes, ["Error: Refused."]);
  assert.deepEqual(h.drawn, [INSTALLING]);
});

test("Update now says whether something on the page is typed and not saved", async () => {
  const box = { tagName: "INPUT", type: "text", value: "ALM", defaultValue: "ALM" };
  const h = harness((command) => {
    if (command === "start") return SCREEN;
    if (command === "update_now") throw "Not saved yet.";
    return null;
  }, { boxes: [box] });
  await settled();
  const press = async () => {
    h.click({ action: "update_now", typed: "" });
    await settled();
    return h.calls.at(-1);
  };
  assert.deepEqual(await press(), ["update_now", { typed: false }]);
  box.value = "ALM Enterprises";
  assert.deepEqual(await press(), ["update_now", { typed: true }]);
  assert.deepEqual(h.notes, ["Not saved yet.", "Not saved yet."]);
  assert.deepEqual(h.drawn, [SCREEN], "what is typed stays on the page");
});
