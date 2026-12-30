// Background sync triggers, single-flight non-queued requests, not going through inTurn,
// work-in-progress redraw guards, scroll preservation, and forced redraw on lost access.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");

const glue = readFileSync(join(__dirname, "../ui/glue.js"), "utf8");
const flush = () => new Promise((resolve) => setImmediate(resolve));

function element(extra = {}) {
  const listeners = {};
  const classes = new Set();
  return Object.defineProperties({
    attributes: {},
    setAttribute(name, value) { this.attributes[name] = value; },
    removeAttribute(name) { delete this.attributes[name]; },
    scrollIntoView() {},
    dataset: {},
    listeners,
    children: [],
    addEventListener(type, fn) {
      listeners[type] = fn;
    },
    classList: {
      add: (c) => classes.add(c),
      remove: (c) => classes.delete(c),
      toggle: (c, on) => (on ? classes.add(c) : classes.delete(c)),
      contains: (c) => classes.has(c),
    },
    replaceChildren(...kids) {
      this.children = kids;
    },
    prepend() {},
    querySelector: () => null,
    closest: () => null,
  }, Object.getOwnPropertyDescriptors(extra));
}

function harness(invoke, { tab = "sales", busy = false, sync = "sync_pull", account = "owner@alm.test · Owner", authority = "REST · 127.0.0.1:3000", dot = "syncdot ok" } = {}) {
  const calls = [];
  let drawn = 0;
  let currentTab = tab;
  let isBusy = busy;
  let syncAttr = sync;
  let modal = null;
  let html = "";
  let curAuthority = authority;
  let curDot = dot;
  const sessionTemplate = () => ({
    dataset: {
      account,
      authority: curAuthority,
      dot: curDot,
      ...(syncAttr ? { sync: syncAttr } : {}),
    },
  });
  const navTemplate = () => ({
    content: {},
    dataset: { title: `Title ${currentTab}`, subtitle: "", tab: currentTab },
  });
  const view = element({
    scrollTop: 0,
    set innerHTML(value) {
      html = value;
      drawn += 1;
      const m = /data-tab="([^"]+)"/.exec(value);
      if (m) currentTab = m[1];
    },
    get innerHTML() { return html; },
    querySelector(selector) {
      if (selector === "#screen-nav") return navTemplate();
      if (selector === "#screen-session") return sessionTemplate();
      if (selector === "#screen-modal") return modal;
      if (selector === "[data-busy]") return isBusy || html.includes("data-busy") ? {} : null;
      return null;
    },
  });
  const toasts = element({
    append(node) { this.children.push(node); },
  });
  const ids = {
    app: element(),
    view,
    nav: element(),
    overlay: element(),
    modalmount: element(),
    toasts,
    "top-actions": element(),
    ttl: { textContent: "" },
    tsub: { textContent: "" },
    bizline: { textContent: "" },
    synctxt: { textContent: "" },
    syncdot: { className: "" },
  };
  const windowListeners = {};
  const document = {
    hidden: false,
    activeElement: null,
    listeners: {},
    addEventListener(type, fn) {
      this.listeners[type] = fn;
    },
    getElementById: (id) => ids[id] ?? null,
    createElement: () => element({ remove() {} }),
    body: element({ append() {} }),
  };
  class FormData {
    constructor(form) {
      this.entries = Object.entries(form.values || {});
    }
    [Symbol.iterator]() {
      return this.entries[Symbol.iterator]();
    }
  }
  const window = {
    addEventListener(type, fn) {
      windowListeners[type] = fn;
    },
    __TAURI__: {
      core: {
        invoke: async (command, args) => {
          calls.push({ command, args: JSON.parse(JSON.stringify(args ?? null)) });
          return invoke(command, args);
        },
      },
    },
  };
  runInNewContext(glue, {
    document,
    window,
    FormData,
    URLSearchParams,
    setTimeout,
    clearTimeout,
    Map,
    navigator: { clipboard: { writeText: async () => {} } },
  });
  const clickScreen = (nextTab) => {
    const button = { tagName: "BUTTON", dataset: { action: "screen", tab: nextTab } };
    return ids.app.listeners.click({
      target: { closest: (s) => (s.includes("data-fill") ? null : button) },
    });
  };
  return {
    calls,
    ids,
    view,
    document,
    windowListeners,
    clickScreen,
    get drawn() { return drawn; },
    set drawn(v) { drawn = v; },
    setBusy(v) { isBusy = v; },
    setSync(v) { syncAttr = v; },
    setFooter(a, d) { curAuthority = a; curDot = d; },
    setModal(v) { modal = v; },
  };
}

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return { promise, resolve, reject };
}

test("opening a screen draws at once, then sync_pull updates footer and redraws only when changed", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let pull = deferred();
  const h = harness((command, args) => {
    if (command === "start") return '<div data-tab="bill">start</div>';
    if (command === "screen") return `<div data-tab="${args.tab}">screen:${args.tab}:${h.calls.length}</div>`;
    if (command === "sync_pull") return pull.promise;
    return "";
  }, { tab: "bill" });
  await flush();
  await flush();
  assert.equal(h.view.innerHTML, '<div data-tab="bill">start</div>');
  assert.equal(h.calls.filter((c) => c.command === "sync_pull").length, 1);
  // Finish the startup check before clicking Sales.
  pull.resolve({ authority: "REST · 127.0.0.1:3000 · Synced 28 Dec, 02:59 am", dot: "syncdot ok", changed: false, force: false, html: null });
  await flush();
  await flush();
  pull = deferred();

  // Opening a screen draws immediately even while sync_pull stays unresolved.
  await h.clickScreen("sales");
  assert.match(h.view.innerHTML, /^<div data-tab="sales">screen:sales:/);
  assert.equal(h.calls.filter((c) => c.command === "sync_pull").length, 2);
  assert.equal(h.calls.filter((c) => c.command === "screen").length, 1);
  const drawnAfterClick = h.drawn;

  // changed: false updates footer without redrawing the screen.
  pull.resolve({ authority: "REST · 127.0.0.1:3000 · Synced 28 Dec, 03:00 am", dot: "syncdot ok", changed: false, force: false, html: null });
  await flush();
  await flush();
  assert.equal(h.drawn, drawnAfterClick);
  assert.equal(h.calls.filter((c) => c.command === "screen").length, 1);
  assert.equal(h.ids.synctxt.textContent, "REST · 127.0.0.1:3000 · Synced 28 Dec, 03:00 am");
  assert.equal(h.ids.syncdot.className, "syncdot ok");

  // changed: true redraws the current screen and updates footer.
  pull = deferred();
  await h.clickScreen("customers");
  const drawnBeforeChange = h.drawn;
  h.setFooter("REST · 127.0.0.1:3000 · Synced 28 Dec, 03:01 am", "syncdot ok");
  pull.resolve({ authority: "REST · 127.0.0.1:3000 · Synced 28 Dec, 03:01 am", dot: "syncdot ok", changed: true, force: false, html: null });
  await flush();
  await flush();
  assert.equal(h.drawn, drawnBeforeChange + 1);
  assert.equal(h.calls.filter((c) => c.command === "screen").length, 3);
  assert.equal(h.calls.at(-1).command, "screen");
  assert.equal(h.calls.at(-1).args.tab, "customers");
  assert.equal(h.ids.synctxt.textContent, "REST · 127.0.0.1:3000 · Synced 28 Dec, 03:01 am");
});

test("60s poll, 3s visibilitychange, and online triggers respect hidden state and cancel properly", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const h = harness((command) => {
    if (command === "start") return '<div data-tab="sales">start</div>';
    if (command === "sync_pull") return { authority: "REST · Synced", dot: "syncdot ok", changed: false, force: false, html: null };
    return "";
  }, { tab: "sales" });
  await flush();
  await flush();
  const pulls = () => h.calls.filter((c) => c.command === "sync_pull").length;
  assert.equal(pulls(), 1);

  // 60s cadence while visible.
  t.mock.timers.tick(59999);
  await flush();
  assert.equal(pulls(), 1);
  t.mock.timers.tick(1);
  await flush();
  assert.equal(pulls(), 2);

  // Hidden tab skips the 60s poll.
  h.document.hidden = true;
  t.mock.timers.tick(60000);
  await flush();
  assert.equal(pulls(), 2);

  // Becoming visible fires after 3s, not before.
  h.document.hidden = false;
  h.document.listeners.visibilitychange?.();
  t.mock.timers.tick(2999);
  await flush();
  assert.equal(pulls(), 2);
  t.mock.timers.tick(1);
  await flush();
  assert.equal(pulls(), 3);

  // Hiding again before 3s cancels the pending visibility pull.
  h.document.hidden = true;
  h.document.listeners.visibilitychange?.();
  h.document.hidden = false;
  h.document.listeners.visibilitychange?.();
  t.mock.timers.tick(1500);
  h.document.hidden = true;
  h.document.listeners.visibilitychange?.();
  t.mock.timers.tick(2000);
  await flush();
  assert.equal(pulls(), 3);

  // Online fires immediately.
  h.document.hidden = false;
  assert.equal(typeof h.windowListeners.online, "function", "online listener must be registered");
  h.windowListeners.online();
  await flush();
  assert.equal(pulls(), 4);
});

test("single-flight never queues a second sync_pull and never blocks typing or screens via inTurn", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const pull = deferred();
  const target = { outerHTML: "old" };
  const h = harness((command, args) => {
    if (command === "start") return '<div data-tab="sales">start</div>';
    if (command === "screen") return `<div data-tab="${args.tab}">ok:${args.tab}</div>`;
    if (command === "cash_live") return '<div id="cash-system">live-updated</div>';
    if (command === "sync_pull") return pull.promise;
    return "";
  }, { tab: "sales" });
  h.document.getElementById = ((get) => (id) => (id === "cash-system" ? target : get(id)))(h.document.getElementById);
  await flush();

  // Start one in-flight sync_pull.
  await h.clickScreen("customers");
  const pulls = () => h.calls.filter((c) => c.command === "sync_pull").length;
  assert.equal(pulls(), 1);

  // Trigger every source while pull is unresolved.
  await h.clickScreen("stock");
  assert.equal(h.view.innerHTML, '<div data-tab="stock">ok:stock</div>', "screen switch must not wait for sync_pull");
  h.windowListeners.online?.();
  h.document.hidden = false;
  h.document.listeners.visibilitychange?.();
  t.mock.timers.tick(65000);
  await flush();
  assert.equal(pulls(), 1, "no second sync_pull may start while one is in flight");

  // Typing in a data-live form finishes while sync_pull is still unresolved.
  const form = {
    isConnected: true,
    values: { cash: "25" },
    dataset: { live: "cash_live", target: "cash-system", payload: "terms" },
  };
  const input = { name: "cash", dataset: {}, closest: (s) => (s === "form[data-live]" ? form : null) };
  h.ids.view.listeners.input({ target: input });
  t.mock.timers.tick(300);
  await flush();
  await flush();
  assert.equal(target.outerHTML, '<div id="cash-system">live-updated</div>', "live typing must not wait for sync_pull");

  // Resolving the first pull does NOT trigger a queued second pull immediately.
  pull.resolve({ authority: "REST · Synced", dot: "syncdot ok", changed: false, force: false, html: null });
  await flush();
  await flush();
  assert.equal(pulls(), 1, "no queued sync_pull may fire right after the first finishes");
});

test("changed sync_pull does not redraw over work in progress, keeps scroll when idle, and force redraws over busy", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const h = harness((command, args) => {
    if (command === "start") return '<div data-tab="sales">start</div>';
    if (command === "screen") return `<div data-tab="${args.tab}">redrawn</div>`;
    if (command === "sync_pull") return currentReply;
    return "";
  }, { tab: "sales" });
  let currentReply = { authority: "REST · Synced 1", dot: "syncdot ok", changed: true, force: false, html: null };
  await flush();

  const cases = [
    ["dialog open", () => h.ids.overlay.classList.add("show"), () => h.ids.overlay.classList.remove("show")],
    ["focused INPUT", () => { h.document.activeElement = { tagName: "INPUT" }; }, () => { h.document.activeElement = null; }],
    ["focused SELECT", () => { h.document.activeElement = { tagName: "SELECT" }; }, () => { h.document.activeElement = null; }],
    ["focused TEXTAREA", () => { h.document.activeElement = { tagName: "TEXTAREA" }; }, () => { h.document.activeElement = null; }],
    ["data-busy markup", () => h.setBusy(true), () => h.setBusy(false)],
    ["typing waiting", () => {
      const form = { isConnected: true, values: { q: "1" }, dataset: { live: "cash_live", target: "cash-system", payload: "terms" } };
      const input = { id: "box-1", name: "q", value: "1", dataset: {}, closest: (s) => (s === "form[data-live]" ? form : null) };
      h.ids.view.listeners.input({ target: input });
    }, () => {
      t.mock.timers.tick(300);
    }],
  ];

  for (const [label, setup, teardown] of cases) {
    const before = h.drawn;
    setup();
    h.windowListeners.online?.();
    await flush();
    await flush();
    assert.equal(h.drawn, before, `must not redraw over ${label}`);
    assert.equal(h.ids.synctxt.textContent, "REST · Synced 1", `footer still updates when ${label}`);
    teardown();
    await flush();
  }

  // When idle, changed: true redraws and preserves scrollTop.
  h.view.scrollTop = 420;
  currentReply = { authority: "REST · Synced 2", dot: "syncdot ok", changed: true, force: false, html: null };
  const beforeIdle = h.drawn;
  h.windowListeners.online?.();
  await flush();
  await flush();
  assert.equal(h.drawn, beforeIdle + 1, "idle screen must redraw on changed: true");
  assert.equal(h.view.scrollTop, 420, "background redraw must keep scrollTop");

  // force: true draws even over dialog + focused input + data-busy.
  h.ids.overlay.classList.add("show");
  h.document.activeElement = { tagName: "INPUT" };
  h.setBusy(true);
  h.setSync(null);
  currentReply = {
    authority: "REST · 127.0.0.1:3000",
    dot: "syncdot off",
    changed: true,
    force: true,
    html: '<div data-tab="review">Sign in</div>',
  };
  h.setSync("sync_pull");
  const beforeForce = h.drawn;
  h.windowListeners.online?.();
  await flush();
  await flush();
  assert.equal(h.drawn, beforeForce + 1, "force: true must draw even over work in progress");
  assert.equal(h.view.innerHTML, '<div data-tab="review">Sign in</div>');
});

test("first screen starts sync_pull immediately, reply.toast shows as a toast, and Check again calls sync_pull", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let reply = {
    authority: "REST · 127.0.0.1:3000 · No connection since 28 Dec, 03:00 am",
    dot: "syncdot off",
    changed: false,
    force: false,
    html: null,
    toast: "Sync problem: will retry (no connection)",
  };
  const h = harness((command) => {
    if (command === "start") return '<div data-tab="bill">locked <button data-action="sync_now">Check again</button></div>';
    if (command === "sync_pull") return reply;
    return "";
  }, { tab: "bill" });
  await flush();
  await flush();
  assert.equal(
    h.calls.filter((c) => c.command === "sync_pull").length,
    1,
    "page must ask for changes right after drawing the first screen",
  );
  const toasts = h.ids.toasts.children;
  assert.ok(
    toasts.some((node) => node.textContent === "Sync problem: will retry (no connection)"),
    `toast must show reply.toast, got ${JSON.stringify(toasts.map((n) => n.textContent))}`,
  );
  // Locked page continues to ask when "Check again" is pressed.
  reply = {
    authority: "REST · 127.0.0.1:3000 · Synced 28 Dec, 03:01 am",
    dot: "syncdot ok",
    changed: true,
    force: false,
    html: null,
    toast: null,
  };
  const btn = { tagName: "BUTTON", dataset: { action: "sync_now" } };
  await h.ids.app.listeners.click({
    target: { closest: (s) => (s.includes("data-action") ? btn : null) },
  });
  await flush();
  await flush();
  assert.equal(
    h.calls.filter((c) => c.command === "sync_pull").length,
    2,
    "Check again must call sync_pull",
  );
});

test("a pull's subtitle replaces the header's while its screen is open, and not another screen's", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let pull = deferred();
  const h = harness((command, args) => {
    if (command === "start") return '<div data-tab="bill" data-busy>start</div>';
    if (command === "screen") return `<div data-tab="${args.tab}">${args.tab}</div>`;
    if (command === "sync_pull") return pull.promise;
    return "";
  }, { tab: "bill" });
  await flush();
  await flush();
  const reply = { authority: "REST · Synced", dot: "syncdot ok", changed: true, force: false, html: null };
  const drawn = h.drawn;
  pull.resolve({ ...reply, subtitle: "Estimate #42" });
  await flush();
  await flush();
  assert.equal(h.ids.tsub.textContent, "Estimate #42");
  assert.equal(h.drawn, drawn, "a bill being typed is not drawn again");

  // Asked for by New Bill, answered after Sales was opened.
  pull = deferred();
  t.mock.timers.tick(60000);
  await flush();
  assert.equal(h.calls.filter((c) => c.command === "sync_pull").length, 2);
  await h.clickScreen("sales");
  pull.resolve({ ...reply, changed: false, subtitle: "Estimate #43" });
  await flush();
  await flush();
  assert.equal(h.ids.tsub.textContent, "");
});

test("a toast with toast_good looks like good news, any other one like a warning", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const cases = [
    { toast: "Saved on the server: the payment ✓", toast_good: true, look: ["toast good", "status"] },
    { toast: "Sync problem: will retry (no connection)", toast_good: false, look: ["toast warn", "alert"] },
  ];
  for (const { look, ...said } of cases) {
    const h = harness((command) => {
      if (command === "start") return '<div data-tab="sales">start</div>';
      if (command === "sync_pull") return { authority: "REST · Synced", dot: "syncdot ok", changed: false, force: false, html: null, ...said };
      return "";
    }, { tab: "sales" });
    await flush();
    await flush();
    const [shown] = h.ids.toasts.children;
    assert.equal(shown.textContent, said.toast);
    assert.deepEqual([shown.className, shown.attributes.role], look);
  }
});

test("Check again shows status_note when still offline, including when pressed while a check is running", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let first = deferred();
  const h = harness((command) => {
    if (command === "start") return '<div data-tab="bill"><button data-action="sync_now">Check again</button></div>';
    if (command === "sync_pull") return first.promise;
    return "";
  }, { tab: "bill" });
  await flush();
  await flush();
  assert.equal(h.calls.filter((c) => c.command === "sync_pull").length, 1);

  // Press Check again while the first check is still running: stays single-flight, shows note when done.
  const btn = { tagName: "BUTTON", dataset: { action: "sync_now" } };
  await h.ids.app.listeners.click({
    target: { closest: (s) => (s.includes("data-action") ? btn : null) },
  });
  assert.equal(h.calls.filter((c) => c.command === "sync_pull").length, 1);
  first.resolve({
    authority: "REST · 127.0.0.1:3000 · No connection since 28 Dec, 03:00 am",
    dot: "syncdot off",
    changed: false,
    force: false,
    html: null,
    toast: null,
    status_note: "Still no connection. Try again once connected.",
  });
  await flush();
  await flush();
  assert.ok(
    h.ids.toasts.children.some((n) => n.textContent === "Still no connection. Try again once connected."),
    "manual Check again must report when still offline",
  );

  // Pressing Check again when idle also shows status_note.
  h.ids.toasts.children = [];
  first = deferred();
  await h.ids.app.listeners.click({
    target: { closest: (s) => (s.includes("data-action") ? btn : null) },
  });
  first.resolve({
    authority: "REST · 127.0.0.1:3000 · No connection since 28 Dec, 03:00 am",
    dot: "syncdot off",
    changed: false,
    force: false,
    html: null,
    toast: null,
    status_note: "Still no connection. Try again once connected.",
  });
  await flush();
  await flush();
  assert.equal(h.calls.filter((c) => c.command === "sync_pull").length, 2);
  assert.ok(
    h.ids.toasts.children.some((n) => n.textContent === "Still no connection. Try again once connected."),
  );
});
