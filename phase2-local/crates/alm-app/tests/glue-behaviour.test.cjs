// Generic glue behaviours driven by Rust markup: modal, live fragments, search/pick, clipboard.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");

const glue = readFileSync(join(__dirname, "../ui/glue.js"), "utf8");
const tick = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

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
      toggle: (c, on = !classes.has(c)) => (on ? classes.add(c) : classes.delete(c)),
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

function searchWidget(h, fields, fills = ["product=1"], form) {
  const buttons = fills.map((fill) => element({ dataset: { fill } }));
  const rows = buttons.map((button) => element({ querySelector: () => button }));
  const list = element({
    id: "test-list",
    scrollHeight: 200,
    set innerHTML(html) { this.html = html; this.children = rows; },
    get innerHTML() { return this.html || ""; },
    contains: (node) => buttons.includes(node) && list.children.length > 0,
  });
  const input = element({ ...fields, isConnected: true, focus() { h.document.activeElement = this; } });
  const opener = element({ dataset: { searchOpen: "" }, focus() { h.document.activeElement = this; } });
  const nodes = { "input[data-search]": input, "button[data-search-open]": opener, ".autolist": list };
  const widget = element({
    querySelector: (selector) => nodes[selector],
    contains: (node) => node === input || node === opener || list.contains(node),
  });
  input.closest = (s) => s === ".autobox" ? widget : null;
  opener.closest = (s) => s === "button[data-search-open]" ? opener : s === ".autobox" ? widget : null;
  for (const button of buttons) {
    button.closest = (s) => s === "form" ? form : s.includes("button[data-fill]") ? button : null;
  }
  const click = (target = opener) => h.ids.app.listeners.click({ target });
  const key = (key, target = input) => {
    const event = { target, key, preventDefault() { this.prevented = true; } };
    const done = h.document.listeners.keydown(event);
    return { event, done };
  };
  return { input, opener, list, rows, buttons, click, key };
}

function harness(responses, windowExtra = {}) {
  const calls = [];
  const view = element({
    querySelector: (selector) => (selector === "#screen-modal" ? null : { content: {}, dataset: {} }),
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
    ttl: {},
    tsub: {},
    bizline: {},
    synctxt: {},
    syncdot: {},
  };
  const clipboard = [];
  const document = {
    activeElement: null,
    listeners: {},
    addEventListener(type, fn) { this.listeners[type] = fn; },
    getElementById: (id) => ids[id],
    createElement: () => {
      const node = element({
        remove() {
          const i = toasts.children.indexOf(node);
          if (i >= 0) toasts.children.splice(i, 1);
        },
      });
      return node;
    },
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
  const context = {
    document,
    FormData,
    URLSearchParams,
    setTimeout: (fn, delay) => {
      const t = setTimeout(fn, delay);
      t.unref?.();
      return t;
    },
    clearTimeout,
    Map,
    navigator: { clipboard: { writeText: async (text) => clipboard.push(text) } },
    window: {
      ...windowExtra,
      __TAURI__: {
        core: {
          invoke: async (command, args) => {
            calls.push({ command, args: JSON.parse(JSON.stringify(args ?? null)) });
            const response = responses[command];
            return typeof response === "function" ? response(args) : response ?? "";
          },
        },
      },
    },
  };
  runInNewContext(glue, context);
  return { calls, ids, view, document, clipboard, window: context.window };
}

test("a rendered screen-modal template opens the overlay and a plain screen closes it", async () => {
  const h = harness({ screen: "<p>screen</p>" });
  const modal = { content: "MODAL" };
  h.view.querySelector = (selector) =>
    selector === "#screen-modal" ? modal : { content: {}, dataset: {} };
  await tick(5);
  assert.deepEqual(h.ids.modalmount.children, ["MODAL"]);
  assert.equal(h.ids.overlay.classList.contains("show"), true);
  h.view.querySelector = (selector) =>
    selector === "#screen-modal" ? null : { content: {}, dataset: {} };
  const button = { tagName: "BUTTON", dataset: { action: "screen", tab: "sales" } };
  await h.ids.app.listeners.click({ target: { closest: (s) => (s.includes("data-fill") ? null : button) } });
  assert.deepEqual(h.ids.modalmount.children, []);
  assert.equal(h.ids.overlay.classList.contains("show"), false);
});

test("a message Rust draws with a page is a toast over it, and a page without one shows none", async () => {
  const h = harness({ screen: "<p>screen</p>" });
  let said = { content: { textContent: "Bill #1001 posted ✓" }, dataset: { kind: "good" } };
  h.view.querySelector = (selector) =>
    selector === "#screen-modal" ? null : selector === "#screen-toast" ? said : { content: {}, dataset: {} };
  await tick(5);
  const button = { tagName: "BUTTON", dataset: { action: "screen", tab: "sales" } };
  const press = () => h.ids.app.listeners.click({ target: { closest: (s) => (s.includes("data-fill") ? null : button) } });
  const shown = () => h.ids.toasts.children.map((toast) => [toast.textContent, toast.className]);
  assert.deepEqual(shown(), [["Bill #1001 posted ✓", "toast good"]]);
  // The page drawn next has no message: the toast stays its time, and is not shown again.
  said = null;
  await press();
  assert.deepEqual(shown(), [["Bill #1001 posted ✓", "toast good"]]);
  // A warning takes the place of the refusal before it, as every warning does.
  said = { content: { textContent: "Prices changed." }, dataset: { kind: "warn" } };
  await press();
  assert.deepEqual(shown().at(-1), ["Prices changed.", "toast warn"]);
});

test("screen privacy turns amount masking on and back off", async () => {
  const h = harness({ screen: "<p>screen</p>" });
  let privacy = "on";
  h.view.querySelector = (selector) => selector === "#screen-theme"
    ? { dataset: { theme: "light", privacy } }
    : selector === "#screen-session" ? null : { content: {}, dataset: {} };
  await tick(5);
  assert.equal(h.document.body.classList.contains("privon"), true);
  privacy = "off";
  const button = { tagName: "BUTTON", dataset: { action: "screen", tab: "sales" } };
  await h.ids.app.listeners.click({ target: { closest: (s) => (s.includes("data-fill") ? null : button) } });
  assert.equal(h.document.body.classList.contains("privon"), false);
});

test("a tap on a masked amount shows that one, the next hides it, and nothing under it is pressed", async () => {
  const h = harness({ screen: "<p>screen</p>" });
  await tick(5);
  const amount = element();
  const tap = (target) => {
    const event = { target, stopped: false, prevented: false };
    event.stopPropagation = () => { event.stopped = true; };
    event.preventDefault = () => { event.prevented = true; };
    h.document.listeners.click(event);
    return [event.stopped, event.prevented];
  };
  const inAmount = { closest: (s) => (s === ".priv" ? amount : null) };
  assert.deepEqual(tap(inAmount), [false, false], "with the figures shown a tap is the card's own");
  assert.equal(amount.classList.contains("reveal"), false);
  h.document.body.classList.add("privon");
  assert.deepEqual(tap(inAmount), [true, true]);
  assert.equal(amount.classList.contains("reveal"), true);
  assert.deepEqual(tap({ closest: () => null }), [false, false], "beside an amount a tap is the card's own");
  assert.equal(amount.classList.contains("reveal"), true);
  assert.deepEqual(tap(inAmount), [true, true]);
  assert.equal(amount.classList.contains("reveal"), false);
});

test("data-live forms send their fields and the changed box, then replace only the target", async () => {
  const target = { outerHTML: "old" };
  const h = harness({ cash_live: '<div id="cash-system">new</div>' });
  h.document.getElementById = ((get) => (id) => (id === "cash-system" ? target : get(id)))(
    h.document.getElementById,
  );
  const form = {
    values: { cash: "25", date: "2025-04-30" },
    dataset: { live: "cash_live", target: "cash-system", payload: "terms" },
  };
  const input = { name: "cash", dataset: {}, closest: (s) => (s === "form[data-live]" ? form : null) };
  h.ids.view.listeners.input({ target: input });
  h.ids.view.listeners.input({ target: input });
  await tick(320);
  const live = h.calls.filter((c) => c.command === "cash_live");
  assert.equal(live.length, 1, "debounced to one request");
  assert.deepEqual(live[0].args, { terms: { cash: "25", date: "2025-04-30", _changed: "cash" } });
  assert.equal(target.outerHTML, '<div id="cash-system">new</div>');
});

test("a New Bill row sends its unit change and its typed rate to bill_live by name", async () => {
  const target = { outerHTML: "old" };
  const h = harness({ bill_live: '<div id="bill-body">new</div>' });
  h.document.getElementById = ((get) => (id) => (id === "bill-body" ? target : get(id)))(
    h.document.getElementById,
  );
  const form = {
    values: { line: "1", unit: "Piece", rate: "12.50", qty: "4" },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms" },
  };
  const box = (name) => ({ name, dataset: {}, closest: (s) => (s === "form[data-live]" ? form : null) });
  // A <select> reports its change as an input event too.
  h.ids.view.listeners.input({ target: box("unit") });
  await tick(320);
  form.values = { line: "1", unit: "Piece", rate: "10", qty: "4" };
  h.ids.view.listeners.input({ target: box("rate") });
  await tick(320);
  const live = h.calls.filter((c) => c.command === "bill_live").map((c) => c.args.terms);
  assert.deepEqual(live, [
    { line: "1", unit: "Piece", rate: "12.50", qty: "4", _changed: "unit" },
    { line: "1", unit: "Piece", rate: "10", qty: "4", _changed: "rate" },
  ]);
  assert.equal(target.outerHTML, '<div id="bill-body">new</div>');
});

for (const { name, typed, left, reply } of [
  { name: "a cleared rate stays empty while its box is typed in", typed: "", left: "60.00", reply: "60.00" },
  { name: "a rate is not reformatted while its box is typed in", typed: "14", left: "14.00", reply: "14.00" },
]) {
  test(`${name}, and shows the bill's rate once the box is left`, async () => {
    const h = harness({ bill_live: '<div id="bill-body">new</div>' });
    const form = {
      values: { line: "1", unit: "Packet", rate: typed, qty: "1" },
      dataset: { live: "bill_live", target: "bill-body", payload: "terms" },
    };
    const box = (value) => element({
      id: "bill-rate-1", name: "rate", value, selectionStart: value.length,
      focus() { h.document.activeElement = this; },
      setSelectionRange(start) { this.selectionStart = start; },
      closest: (s) => (s === "form[data-live]" ? form : null),
    });
    const before = box(typed);
    const after = box(reply);
    const target = { set outerHTML(_) { h.document.activeElement = null; } };
    h.document.getElementById = ((get) => (id) =>
      id === "bill-body" ? target : id === "bill-rate-1" ? after : get(id))(h.document.getElementById);
    h.document.activeElement = before;
    h.ids.view.listeners.input({ target: before });
    await tick(320);
    assert.equal(h.document.activeElement, after, "focus stays in the box");
    assert.equal(after.value, typed);
    assert.equal(after.selectionStart, typed.length, "the caret stays where it was");
    after.listeners.blur();
    assert.equal(after.value, left);
  });
}

test("a live reply still updates a box that was not the one typed in", async () => {
  const h = harness({ product_preview: '<div id="product-form">new</div>' });
  const form = {
    values: { buy: "60", margin: "12", sell: "0.00" },
    dataset: { live: "product_preview", target: "product-form", payload: "terms" },
  };
  const box = (id, value) => element({
    id, name: id.slice(8), value, focus() { h.document.activeElement = this; },
    closest: (s) => (s === "form[data-live]" ? form : null),
  });
  const after = box("product-sell", "72.00");
  h.document.getElementById = ((get) => (id) =>
    id === "product-form" ? { outerHTML: "old" } : id === "product-sell" ? after : get(id))(h.document.getElementById);
  h.ids.view.listeners.input({ target: box("product-margin", "12") });
  h.document.activeElement = box("product-sell", "0.00");
  await tick(320);
  assert.equal(h.document.activeElement, after);
  assert.equal(after.value, "72.00", "the new Sell Rate must not be hidden behind the old one");
});

test("Save pressed straight after typing sends the typed line first, once", async () => {
  const h = harness({ bill_live: "<div></div>", bill_header: "" });
  const line = element({
    tagName: "FORM", isConnected: true, values: { line: "1", qty: "5" },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms", action: "bill_quantity" },
  });
  const qty = { name: "qty", dataset: {}, closest: () => line };
  const header = element({ tagName: "FORM", values: { intent: "save" }, dataset: { action: "bill_header", payload: "header" } });

  h.view.listeners.input({ target: qty });
  await h.view.listeners.submit({ target: header, preventDefault() {} });
  await tick(300);

  assert.deepEqual(h.calls.map((c) => c.command).filter((c) => c !== "start"), ["bill_live", "bill_header"]);
  assert.equal(h.calls.find((c) => c.command === "bill_live").args.terms.qty, "5");
});

// A press Rust marks data-once: `answers` holds each request until the test lets it answer.
function onceHarness(commands) {
  const answers = [];
  const h = harness(Object.fromEntries(commands.map((command) =>
    [command, () => new Promise((done, fail) => answers.push({ done, fail }))])));
  const sent = () => h.calls.filter((c) => commands.includes(c.command));
  const click = (button) => h.ids.app.listeners.click({
    target: { closest: (s) => (s.includes("button[data-action]") ? button : null) },
  });
  const submit = (form, submitter) => h.view.listeners.submit({ target: form, submitter, preventDefault() {} });
  return { h, answers, sent, click, submit };
}
const saveButton = (once = "") => ({ dataset: { once } });
const formWith = (action, elements, values = {}) => ({ tagName: "FORM", dataset: { action, payload: "terms" }, elements, values });

test("a second press of a button that saves does nothing until the first is answered", async () => {
  const { h, answers, sent, click } = onceHarness(["sale_confirm"]);
  await tick(5);
  // The page may draw the button again meanwhile: another element, the same markup.
  const button = (id) => ({ tagName: "BUTTON", dataset: { action: "sale_confirm", id, once: "" } });
  click(button("7"));
  click(button("7"));
  click(button("7"));
  await tick(5);
  assert.equal(sent().length, 1);
  answers[0].done("<p>saved</p>");
  await tick(5);
  assert.equal(sent().length, 1, "the other presses were dropped, not kept for later");
  click(button("7"));
  await tick(5);
  assert.equal(sent().length, 2, "pressed again after the answer it goes");
  answers[1].fail(new Error("refused"));
  await tick(5);
  click(button("7"));
  await tick(5);
  assert.equal(sent().length, 3, "a refusal lets the button go again");
  answers[2].done("");
  assert.equal(h.ids.toasts.children.length, 1);
});

test("while a form's Save is on its way Enter and its other buttons do nothing, another row's Save goes", async () => {
  const { answers, sent, submit } = onceHarness(["supplier_quotes"]);
  await tick(5);
  const row = (product) => {
    const save = saveButton(product);
    const add = { dataset: {} };
    return { form: formWith("supplier_quotes", [add, save], { product }), save, add };
  };
  const [first, second] = [row("1"), row("2")];
  submit(first.form, first.save);
  submit(first.form, first.save);
  submit(first.form, first.add);
  submit(first.form);
  submit(second.form, second.save);
  await tick(5);
  answers[0].done("");
  await tick(5);
  assert.deepEqual(sent().map((c) => c.args.terms.product), ["1", "2"]);
  answers[1].done("");
});

test("a button that does not save keeps every press", async () => {
  const { answers, sent, submit, click } = onceHarness(["crate_submit", "order_add"]);
  await tick(5);
  const form = formWith("crate_submit", [{ dataset: {} }, saveButton()]);
  for (let i = 0; i < 3; i++) submit(form, form.elements[0]);
  for (let i = 0; i < 3; i++) click({ tagName: "BUTTON", dataset: { action: "order_add", id: "2" } });
  for (let i = 0; i < 6; i++) {
    await tick(2);
    answers[i].done("");
  }
  await tick(5);
  assert.deepEqual(sent().map((c) => c.command), [...Array(3).fill("crate_submit"), ...Array(3).fill("order_add")]);
});

test("a line's own Set replaces its pending live edit", async () => {
  const h = harness({ bill_live: "<div></div>", bill_quantity: "" });
  const line = element({
    tagName: "FORM", isConnected: true, values: { line: "1", qty: "5" },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms", action: "bill_quantity" },
  });
  h.view.listeners.input({ target: { name: "qty", dataset: {}, closest: () => line } });
  await h.view.listeners.submit({ target: line, preventDefault() {} });
  await tick(300);
  assert.deepEqual(h.calls.map((c) => c.command).filter((c) => c !== "start"), ["bill_quantity"]);
});

test("a live response is dropped when the form was typed in while it was in flight", async () => {
  const target = { outerHTML: "old" };
  const pending = [];
  const h = harness({ product_preview: (args) => new Promise((done) => pending.push({ args, done })) });
  h.document.getElementById = ((get) => (id) => (id === "product-form" ? target : get(id)))(
    h.document.getElementById,
  );
  const form = {
    values: { item: "Syntheti" },
    dataset: { live: "product_preview", target: "product-form", payload: "terms" },
  };
  const input = { name: "item", dataset: {}, closest: (s) => (s === "form[data-live]" ? form : null) };
  h.ids.view.listeners.input({ target: input });
  await tick(270);
  assert.equal(pending.length, 1);
  form.values = { item: "Synthetic Club" };
  h.ids.view.listeners.input({ target: input });
  pending[0].done('<form id="product-form">Syntheti</form>');
  await tick(0);
  assert.equal(target.outerHTML, "old", "the stale fragment would erase the newer typing");
  await tick(270);
  assert.equal(pending.length, 2);
  assert.equal(pending[1].args.terms.item, "Synthetic Club");
  pending[1].done('<form id="product-form">Synthetic Club</form>');
  await tick(0);
  assert.equal(target.outerHTML, '<form id="product-form">Synthetic Club</form>');
});

test("data-search inputs list Rust options and a pick fills fields then submits its intent", async () => {
  const h = harness({
    bill_customer_search: "<button data-fill>opt</button>",
    bill_header: "<p>bill</p>",
  });
  await tick(0);
  const boxes = { customer: { value: "" }, customer_q: { value: "syn" } };
  const appended = [];
  const form = {
    tagName: "FORM",
    dataset: { action: "bill_header", payload: "header" },
    elements: { namedItem: (name) => boxes[name] },
    append: (node) => appended.push(node),
    get values() {
      const values = { customer: boxes.customer.value, customer_q: boxes.customer_q.value };
      for (const node of appended) if (!node.removed) values[node.name] = node.value;
      return values;
    },
  };
  const { input, list, buttons: [option], click } = searchWidget(h, {
    name: "customer_q", value: "syn", dataset: { search: "bill_customer_search" },
    parentNode: element(),
  }, ["customer=batch1-customer&customer_q=Synthetic%20Customer"], form);
  option.dataset.submit = "select";
  h.ids.view.listeners.input({ target: input });
  await tick(200);
  assert.deepEqual(h.calls.find((c) => c.command === "bill_customer_search").args,
    { q: "syn", field: "customer_q" });
  assert.equal(list.innerHTML, "<button data-fill>opt</button>");
  assert.equal(list.classList.contains("show"), true);
  h.document.createElement = () => ({ setAttribute() {}, remove() { this.removed = true; } });
  let prevented = false;
  h.ids.app.listeners.pointerdown({ target: option });
  assert.equal(boxes.customer.value, "", "a touch scroll that starts on a result does not pick it");
  h.ids.app.listeners.mousedown({ target: option, preventDefault() { prevented = true; } });
  assert.equal(prevented, true, "the box keeps focus");
  await click(option);
  await click(option);
  assert.equal(boxes.customer.value, "batch1-customer");
  assert.equal(boxes.customer_q.value, "Synthetic Customer");
  const submit = h.calls.find((c) => c.command === "bill_header");
  assert.deepEqual(submit.args, {
    header: { customer: "batch1-customer", customer_q: "Synthetic Customer", intent: "select" },
  });
  assert.equal(appended[0].removed, true, "temporary intent removed");
  assert.equal(h.calls.filter((c) => c.command === "bill_header").length, 1);
});

test("data-copy writes the Rust-provided text to the clipboard and uses data-copied toast when set", async () => {
  const h = harness({ godown_copy_text: "*Godown Stock* (30-Apr-2025)" });
  const generic = { tagName: "BUTTON", dataset: { copy: "godown_copy_text" } };
  await h.ids.app.listeners.click({
    target: { closest: (s) => (s.includes("data-fill") ? null : generic) },
  });
  await tick(5);
  assert.deepEqual(h.clipboard, ["*Godown Stock* (30-Apr-2025)"]);
  assert.equal(h.calls.at(-1).command, "godown_copy_text");
  assert.equal(h.ids.toasts.children.at(-1).textContent, "Copied ✓");

  const custom = {
    tagName: "BUTTON",
    dataset: { copy: "godown_copy_text", copied: "Godown list copied ✓" },
  };
  await h.ids.app.listeners.click({
    target: { closest: (s) => (s.includes("data-fill") ? null : custom) },
  });
  await tick(5);
  assert.equal(h.ids.toasts.children.at(-1).textContent, "Godown list copied ✓");
});

test("a copy Rust refuses says why, and only the clipboard's failure is a failed copy", async () => {
  const h = harness({
    order_copy_text: "Plan",
    godown_copy_text: () => { throw "Godown list is empty"; },
  });
  await tick(5);
  const press = async (copy) => {
    const button = { tagName: "BUTTON", dataset: { copy } };
    await h.ids.app.listeners.click({
      target: { closest: (s) => (s.includes("data-fill") ? null : button) },
    });
    await tick(5);
    const toast = h.ids.toasts.children.at(-1);
    return [toast.className, toast.textContent];
  };
  assert.deepEqual(await press("godown_copy_text"), ["toast warn", "Godown list is empty"]);
  assert.deepEqual(h.clipboard, []);
  h.clipboard.push = () => { throw new Error("denied"); };
  assert.deepEqual(await press("order_copy_text"), ["toast warn", "Copy failed: Error: denied"]);
});

test("Browse uses the current value without an input event", async () => {
  const h = harness({ receipt_customer_search: "<button>Customer</button>" });
  await tick(0);
  const { input, list, opener, click } = searchWidget(h, {
    name: "customer_q", value: "Syn", dataset: { search: "receipt_customer_search" },
  });
  await click();
  assert.deepEqual(h.calls.find((c) => c.command === "receipt_customer_search"), {
    command: "receipt_customer_search", args: { q: "Syn", field: "customer_q" },
  });
  assert.equal(list.classList.contains("show"), true);
  assert.equal(input.attributes["aria-expanded"], "true");
  assert.equal(opener.attributes["aria-expanded"], "true");
});

test("moving focus within a search widget keeps it open; leaving closes it", async () => {
  const h = harness({ search: "match" });
  await tick(0);
  const { input, opener, list, click } = searchWidget(h, { dataset: { search: "search" } });
  await click();
  h.ids.app.listeners.focusout({ target: input, relatedTarget: opener });
  assert.equal(list.classList.contains("show"), true);
  h.ids.app.listeners.focusout({ target: opener, relatedTarget: null });
  assert.equal(list.classList.contains("show"), false);
});

test("a search list opens upward when the on-screen keyboard leaves no room below the box", async () => {
  let resize = null;
  const viewport = {
    offsetTop: 0,
    height: 400,
    addEventListener: (type, fn) => {
      if (type === "resize") resize = fn;
    },
  };
  const h = harness({ bill_item_search: "<button data-fill>opt</button>" }, { visualViewport: viewport });
  await tick(0);
  const scrolled = [];
  let rect = { top: 330, bottom: 360 };
  const { input, list } = searchWidget(h, {
    name: "product_q",
    value: "lim",
    dataset: { search: "bill_item_search" },
    scrollIntoView: (options) => scrolled.push(options),
    getBoundingClientRect: () => rect,
  });
  h.ids.view.listeners.input({ target: input });
  await tick(200);
  assert.equal(JSON.stringify(scrolled), JSON.stringify([{ block: "center" }]));
  assert.equal(list.classList.contains("up"), true, "no room below: opens upward");
  rect = { top: 40, bottom: 70 };
  viewport.height = 800;
  resize();
  assert.equal(list.classList.contains("up"), false, "keyboard closed: opens below again");
});

test("a search box opens its list when it is entered, once, and any other box opens none", async () => {
  const h = harness({ item_search: "<button data-fill>opt</button>" });
  await tick(0);
  const { input, list } = searchWidget(h, { name: "product_q", value: "", dataset: { search: "item_search" } });
  const asked = () => h.calls.filter(({ command }) => command === "item_search").length;
  h.ids.app.listeners.focusin({ target: element({ name: "qty", value: "1" }) });
  assert.equal(asked(), 0);
  h.ids.app.listeners.focusin({ target: input });
  await tick(0);
  assert.equal(list.classList.contains("show"), true);
  h.ids.app.listeners.focusin({ target: input });
  await tick(0);
  assert.equal(asked(), 1, "an open list is not asked for again");
});

test("a click alone picks an option (assistive technology) and the box reports its list", async () => {
  const h = harness({ item_search: "<button data-fill>opt</button>" });
  await tick(0);
  const boxes = { product: { value: "" } };
  const form = { dataset: {}, elements: { namedItem: (name) => boxes[name] } };
  const { input, opener, list, buttons: [option], click } = searchWidget(h, {
    name: "product_q", value: "lim", dataset: { search: "item_search" },
  }, ["product=1"], form);
  await click();
  await click(option);
  assert.equal(boxes.product.value, "1");
  assert.equal(list.classList.contains("show"), false);
  assert.equal(input.attributes["aria-expanded"], "false");
  assert.equal(opener.attributes["aria-expanded"], "false");
});

test("arrows open and highlight, then Enter picks the active option without submitting the form", async () => {
  const h = harness({ search: "two options" });
  await tick(0);
  const product = { value: "" };
  const form = { dataset: {}, elements: { namedItem: () => product } };
  const { input, list, rows, key } = searchWidget(h, { dataset: { search: "search" } },
    ["product=1", "product=2"], form);
  await key("ArrowDown").done;
  assert.equal(rows[0].attributes["aria-selected"], "true");
  key("ArrowDown");
  assert.equal(rows[0].attributes["aria-selected"], "false");
  assert.equal(rows[1].attributes["aria-selected"], "true");
  assert.equal(input.attributes["aria-activedescendant"], "test-list-option-1");
  key("ArrowUp");
  assert.equal(input.attributes["aria-activedescendant"], "test-list-option-0");
  assert.equal(key("Enter").event.prevented, true);
  assert.equal(product.value, "1");
  assert.equal(list.classList.contains("show"), false);
  assert.equal(input.attributes["aria-activedescendant"], undefined);
  assert.equal(key("Enter").event.prevented, undefined, "a collapsed field keeps normal Enter behavior");
});

for (const dismiss of ["Escape", "outside pointer press", "focus leaving"]) {
  test(`${dismiss} prevents a pending search response from reopening the list`, async () => {
    let resolve;
    const h = harness({ search: () => new Promise((done) => { resolve = done; }) });
    await tick(0);
    const { opener, list, click, key } = searchWidget(h, { dataset: { search: "search" } });
    const pending = click();
    if (dismiss === "Escape") assert.equal(key("Escape", opener).event.prevented, true);
    else if (dismiss === "outside pointer press") h.ids.app.listeners.pointerdown({ target: element() });
    else h.ids.app.listeners.focusout({ target: opener, relatedTarget: null });
    resolve("late option");
    await pending;
    assert.equal(list.classList.contains("show"), false);
    assert.equal(opener.attributes["aria-expanded"], "false");
  });
}

test("file_pick shows the desktop answer, and on Android the bridge copies before file_picked", async () => {
  const click = (h, dataset) =>
    h.ids.app.listeners.click({
      target: { closest: (s) => (s.includes("data-fill") ? null : { tagName: "BUTTON", dataset }) },
    });
  const desktop = harness({ file_pick: "<p>dry run</p>" });
  await tick(5);
  await click(desktop, { action: "file_pick", q: "legacy" });
  assert.equal(desktop.view.innerHTML, "<p>dry run</p>");
  assert.deepEqual(desktop.calls.at(-1), { command: "file_pick", args: { q: "legacy" } });

  const copies = [];
  const android = harness(
    {
      file_pick: "COPY\tcontent://docs/1\t/data/app/legacy-import/picked-legacy-1.json\tlegacy/picked-legacy-1.json",
      file_picked: "<p>picked</p>",
    },
    { AlmAndroid: { copyIn: (uri, dest) => copies.push([uri, dest]) > 0 } },
  );
  await tick(5);
  await click(android, { action: "file_pick", q: "legacy" });
  assert.deepEqual(copies, [["content://docs/1", "/data/app/legacy-import/picked-legacy-1.json"]]);
  assert.deepEqual(android.calls.at(-1), {
    command: "file_picked",
    args: { q: "legacy/picked-legacy-1.json" },
  });
  assert.equal(android.view.innerHTML, "<p>picked</p>");

  const closed = harness({ file_pick: "" });
  await tick(5);
  const before = closed.calls.length;
  await click(closed, { action: "file_pick", q: "backup" });
  assert.equal(closed.calls.length, before + 1, "a closed dialog sends nothing more");
});

test("a button that names its own dialog command shows its answer, and a closed one changes nothing", async () => {
  const click = (h) => {
    const dataset = { action: "file_pick", command: "folder_choose" };
    return h.ids.app.listeners.click({
      target: { closest: (s) => (s.includes("data-fill") ? null : { tagName: "BUTTON", dataset }) },
    });
  };
  for (const [answer, shown] of [["<p>folder set</p>", "<p>folder set</p>"], ["", undefined]]) {
    const h = harness({ folder_choose: answer });
    await tick(5);
    const before = [h.calls.length, h.view.innerHTML];
    await click(h);
    assert.equal(h.calls.length, before[0] + 1);
    assert.equal(h.calls.at(-1).command, "folder_choose");
    assert.equal(h.view.innerHTML, shown ?? before[1]);
  }
});

for (const { field, name, live, search, refresh, input = false, close = false } of [
  { field: "GST quantity", name: "qty_0", live: "gst_live", refresh: true },
  { field: "GST quantity", name: "qty_0", live: "gst_live", refresh: true, input: true },
  { field: "GST autocomplete", name: "item_0", live: "gst_live", search: "gst_item_search", refresh: false },
  { field: "Cash Book amount", name: "cash", live: "cash_live", refresh: false },
  { field: "a GST quantity before closing the editor", name: "qty_0", live: "gst_live", refresh: false, close: true },
]) {
  const events = input ? "input followed by change" : "change without input";
  const outcome = refresh ? "refreshes the GST preview once" : "sends no command";
  test(`${events} on ${field} ${outcome}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const before = '<div id="gst-totals">₹120.00</div>';
    const preview = '<div id="gst-totals">₹240.00</div>';
    const h = harness({ start: "<p>GST form</p>", gst_live: preview });
    const totals = { outerHTML: before };
    h.ids["gst-totals"] = totals;
    const form = {
      isConnected: true,
      values: { qty_0: "2", rate_0: "120", gst_0: "0" },
      dataset: { live, target: "gst-totals", payload: "terms" },
    };
    const target = { name, dataset: { search }, closest: (s) => (s === "form[data-live]" ? form : null) };

    if (input) {
      h.ids.view.listeners.input({ type: "input", target });
      t.mock.timers.tick(100);
    }
    h.ids.app.listeners.change?.({ type: "change", target });
    if (close) form.isConnected = false;
    t.mock.timers.runAll();
    await new Promise(setImmediate);

    assert.deepEqual(h.calls.slice(1), refresh ? [{
      command: "gst_live",
      args: { terms: { qty_0: "2", rate_0: "120", gst_0: "0", _changed: "qty_0" } },
    }] : []);
    assert.equal(totals.outerHTML, refresh ? preview : before);
    assert.equal(h.view.innerHTML, "<p>GST form</p>");
  });
}

test("a data-set button fills its form's field and sends that form's live update at once", async () => {
  const target = { outerHTML: "old" };
  const h = harness({ pay_live: '<div id="pay-totals">₹121</div>' });
  h.document.getElementById = ((get) => (id) => (id === "pay-totals" ? target : get(id)))(
    h.document.getElementById,
  );
  const form = {
    values: { date: "2025-04-30", mode: "Online", paid: "0" },
    dataset: { live: "pay_live", target: "pay-totals", payload: "terms" },
  };
  const paid = {
    name: "paid",
    get value() { return form.values.paid; },
    set value(value) { form.values.paid = value; },
  };
  form.elements = { namedItem: (name) => (name === "paid" ? paid : null) };
  const button = {
    dataset: { set: "paid=120.50" },
    closest: (s) => (s === "button[data-set]" ? button : s === "form" ? form : null),
  };
  await h.ids.app.listeners.click({ target: button });
  assert.equal(form.values.paid, "120.50");
  const live = h.calls.filter((c) => c.command === "pay_live");
  assert.deepEqual(live.map((c) => c.args), [
    { terms: { date: "2025-04-30", mode: "Online", paid: "120.50", _changed: "paid" } },
  ]);
  assert.equal(target.outerHTML, '<div id="pay-totals">₹121</div>');
  assert.deepEqual(h.calls.map((c) => c.command).filter((c) => c !== "start"), ["pay_live"]);

  // Outside a live form it only fills the field.
  delete form.dataset.live;
  button.dataset.set = "paid=0";
  await h.ids.app.listeners.click({ target: button });
  assert.equal(form.values.paid, "0");
  assert.equal(h.calls.filter((c) => c.command === "pay_live").length, 1);
});

// A list's row fills the form above the list, which the button names (form="…"), and the box it
// marks data-enter is typed in next.
test("a data-set button outside its form fills it and enters the box it names", async () => {
  const h = harness({});
  const entered = [];
  const boxes = Object.fromEntries(["item", "cases", "note"].map((name) => [name, {
    value: "old",
    focus: () => entered.push(name),
  }]));
  const form = { dataset: {}, elements: { namedItem: (name) => boxes[name] ?? null } };
  const button = {
    dataset: { set: "item=Rack%20%26%20Bins&cases=1200&note=", enter: "cases" },
    form,
    closest: (s) => (s === "button[data-set]" ? button : null),
  };
  await h.ids.app.listeners.click({ target: button });
  assert.deepEqual(Object.values(boxes).map((box) => box.value), ["Rack & Bins", "1200", ""]);
  assert.deepEqual(entered, ["cases"]);
  assert.deepEqual(h.calls.filter((c) => c.command !== "start"), []);
});

// Rust marks the control a dialog's Esc and backdrop press with data-dismiss (the HTML's
// dismissModal: a changed form asks first); an open suggestion list closes before the dialog.
test("Esc and the backdrop press a dialog's data-dismiss control, after an open list closes", async () => {
  const h = harness({ search: "one option" });
  await tick(0);
  const pressed = [];
  const ask = { click: () => pressed.push("dismiss") };
  h.ids.overlay.querySelector = (selector) => (selector === ".modal [data-dismiss]" ? ask : null);
  h.ids.overlay.classList.add("show");
  const { list, click, key } = searchWidget(h, { dataset: { search: "search" } });
  await click();
  assert.equal(list.classList.contains("show"), true);
  assert.equal(key("Escape").event.prevented, true);
  assert.equal(list.classList.contains("show"), false, "the list closes first");
  assert.deepEqual(pressed, []);
  const composing = { key: "Escape", isComposing: true, target: element(), preventDefault() { this.prevented = true; } };
  h.document.listeners.keydown(composing);
  assert.equal(composing.prevented, undefined, "an Esc that ends an IME composition is the box's");
  assert.deepEqual(pressed, []);
  assert.equal(key("Escape").event.prevented, true);
  assert.deepEqual(pressed, ["dismiss"]);
  h.ids.overlay.listeners.mousedown({ target: element() });
  assert.deepEqual(pressed, ["dismiss"], "a press inside the dialog is not the backdrop");
  h.ids.overlay.listeners.mousedown({ target: h.ids.overlay });
  assert.deepEqual(pressed, ["dismiss", "dismiss"]);
  assert.deepEqual(h.calls.map((c) => c.command).filter((c) => c !== "start" && c !== "search"), []);
});

// Changed with item 10: Esc closes any dialog with nothing typed, as the HTML's dismissModal (L1597).
test("without data-dismiss, Esc and the backdrop press the dialog's close", async () => {
  const h = harness({ sale_restore_close: "<p>sales</p>" });
  await tick(0);
  const close = element({ dataset: { action: "sale_restore_close" } });
  h.ids.overlay.querySelector = (selector) => (selector === ".modal .x[data-action]" ? close : null);
  h.ids.overlay.classList.add("show");
  const esc = { key: "Escape", target: element(), preventDefault() { this.prevented = true; } };
  h.document.listeners.keydown(esc);
  await tick(0);
  assert.equal(esc.prevented, true);
  assert.deepEqual(h.calls.slice(1).map((c) => c.command), ["sale_restore_close"]);
  h.ids.overlay.listeners.mousedown({ target: h.ids.overlay });
  await tick(0);
  assert.deepEqual(h.calls.slice(1).map((c) => c.command), ["sale_restore_close", "sale_restore_close"]);
});

// The HTML's guarded forms (`modal(..., {guard: true})`, L1536, L1573-1593): Rust marks the
// dialog data-guard and renders the question in its <template data-discard>.
function guardedDialog(h, key = "supplier") {
  const shown = { question: null };
  const close = element({ dataset: { action: `${key}_close` } });
  close.closest = (s) => (s.includes("button[data-action]") ? close : null);
  const answer = (value) => {
    const button = element({ dataset: { discard: value } });
    button.closest = (s) => (s === "button[data-discard]" ? button : null);
    return button;
  };
  const question = element({ remove() { shown.question = null; } });
  const template = { content: { cloneNode: () => question } };
  const form = element({
    dataset: { guard: key },
    hidden: false,
    querySelector: (s) => (s === "template[data-discard]" ? template : s === ".x[data-action]" ? close : null),
  });
  const mount = h.ids.modalmount;
  mount.append = (node) => { shown.question = node; };
  mount.querySelector = (s) => (s === ".modal[data-guard]" ? form : s === "[data-discard-question]" ? shown.question : null);
  h.ids.overlay.querySelector = (s) => (s === ".modal .x[data-action]" ? close : null);
  h.ids.view.querySelector = () => ({ content: {}, dataset: {} });
  const body = element();
  const field = element({ name: "name", dataset: {} });
  field.closest = (s) => (s === ".modal[data-guard] .body" ? body : null);
  const opener = element({ dataset: { action: `${key}_edit` } });
  opener.closest = (s) => (s.includes("button[data-action]") ? opener : null);
  const open = async () => { await h.ids.app.listeners.click({ target: opener }); await tick(0); };
  const esc = async () => {
    const event = { key: "Escape", target: element(), preventDefault() { this.prevented = true; } };
    h.document.listeners.keydown(event);
    await tick(0);
    return event;
  };
  const commands = () => h.calls.map((c) => c.command).filter((c) => c !== "start");
  return { form, field, question, shown, yes: answer("yes"), no: answer("no"), open, esc, commands };
}

test("a guarded dialog with nothing typed closes on Esc", async () => {
  const h = harness({});
  await tick(0);
  const d = guardedDialog(h);
  await d.open();
  assert.equal((await d.esc()).prevented, true);
  assert.deepEqual(d.commands(), ["supplier_edit", "supplier_close"]);
  assert.equal(d.shown.question, null);
});

test("once typed in, Esc and the backdrop ask; Keep editing goes back and Discard closes", async () => {
  const h = harness({});
  await tick(0);
  const d = guardedDialog(h);
  await d.open();
  h.ids.overlay.listeners.input({ target: d.field });
  await d.esc();
  assert.equal(d.shown.question, d.question, "the question is shown");
  assert.equal(d.form.hidden, true, "over the form, which keeps what was typed");
  assert.deepEqual(d.commands(), ["supplier_edit"], "nothing is sent");
  await d.esc();
  assert.equal(d.shown.question, null, "Esc on the question keeps editing");
  assert.equal(d.form.hidden, false);
  h.ids.overlay.listeners.mousedown({ target: h.ids.overlay });
  assert.equal(d.shown.question, d.question);
  await h.ids.app.listeners.click({ target: d.no });
  assert.equal(d.shown.question, null);
  assert.deepEqual(d.commands(), ["supplier_edit"]);
  h.ids.overlay.listeners.mousedown({ target: h.ids.overlay });
  await h.ids.app.listeners.click({ target: d.yes });
  await tick(0);
  assert.equal(d.shown.question, null);
  assert.deepEqual(d.commands(), ["supplier_edit", "supplier_close"]);
});

test("the dialog drawn again keeps its mark; another dialog starts clean", async () => {
  const h = harness({});
  await tick(0);
  const d = guardedDialog(h, "crate_builder");
  await d.open();
  h.ids.app.listeners.change({ target: d.field });
  await d.open();
  await d.esc();
  assert.equal(d.shown.question, d.question, "a full redraw of the same dialog still asks");
  await d.esc();
  d.form.dataset.guard = "customer";
  await d.open();
  await d.esc();
  assert.equal(d.shown.question, null);
  assert.deepEqual(d.commands().slice(-1), ["crate_builder_close"]);
});

test("a data-flush form sends its pending live edit before an action outside it", async () => {
  const h = harness({ sale_edit_live: '<div id="edit-items"></div>', sale_edit_close: "<p>sales</p>" });
  await tick(0);
  const form = element({
    tagName: "FORM", isConnected: true, values: { id: "trial:dev-1", qty_0: "5" },
    dataset: { live: "sale_edit_live", target: "edit-items", payload: "terms", action: "sale_edit_save", flush: "" },
  });
  const qty = { name: "qty_0", dataset: {}, closest: () => form };
  const close = element({ dataset: { action: "sale_edit_close" } });
  close.closest = (s) => (s.includes("button[data-action]") ? close : null);
  const commands = () => h.calls.map((c) => c.command).filter((c) => c !== "start");

  h.ids.overlay.listeners.input({ target: qty });
  await h.ids.app.listeners.click({ target: close });
  assert.deepEqual(commands(), ["sale_edit_live", "sale_edit_close"]);
  assert.equal(h.calls.find((c) => c.command === "sale_edit_live").args.terms.qty_0, "5");
  await tick(300);
  assert.deepEqual(commands(), ["sale_edit_live", "sale_edit_close"], "nothing is sent late");

  // Without data-flush the pending edit would follow the close and reach a closed dialog.
  delete form.dataset.flush;
  h.calls.length = 0;
  h.ids.overlay.listeners.input({ target: qty });
  await h.ids.app.listeners.click({ target: close });
  assert.deepEqual(commands(), ["sale_edit_close"]);
  await tick(300);
  assert.deepEqual(commands(), ["sale_edit_close", "sale_edit_live"]);
});

test("a data-leave form goes when its box is left or Enter is pressed in it, once, and a refused text goes again", async () => {
  let refuse = false;
  const h = harness({
    supplier_quotes: () => {
      if (refuse) throw "FIELD\tprice-1-0\tLime — Depot: not saved";
      return '<div id="compare-said"></div>';
    },
    compare_close: "<p>products</p>",
  });
  await tick(0);
  const form = element({
    tagName: "FORM", isConnected: true, values: { product: "1", s0: "68" },
    dataset: { live: "supplier_quotes", target: "compare-said", payload: "terms", leave: "", flush: "" },
  });
  const box = element({ id: "price-1-0", name: "s0", value: "68", form, focus() {}, select() {}, closest: (s) => (s === "form[data-live]" ? form : null) });
  form.elements = [box];
  h.ids["price-1-0"] = box;
  const quotes = () => h.calls.filter((c) => c.command === "supplier_quotes").length;
  const leave = () => h.ids.app.listeners.focusout({ target: box, relatedTarget: null });

  h.ids.overlay.listeners.input({ target: box });
  h.document.activeElement = box;
  await tick(320);
  assert.equal(quotes(), 0, "not while it is typed");
  leave();
  await tick(10);
  assert.equal(quotes(), 0, "drawn again, it has the focus back");
  h.document.activeElement = null;
  leave();
  await tick(10);
  leave();
  await tick(10);
  assert.equal(quotes(), 1, "left again with nothing typed");
  assert.equal(h.calls.at(-1).args.terms._changed, "s0");

  refuse = true;
  h.ids.overlay.listeners.input({ target: box });
  await h.ids.overlay.listeners.submit({ target: form, preventDefault() {} });
  await tick(10);
  assert.equal(quotes(), 2, "Enter");
  assert.equal(box.attributes["aria-invalid"], "true");
  assert.match(h.ids.toasts.children.at(-1).textContent, /Lime — Depot: not saved/);
  leave();
  await tick(10);
  assert.equal(quotes(), 3, "a lost save goes again as it is left again");
  const close = element({ dataset: { action: "compare_close", drop: "" } });
  close.closest = (s) => (s.includes("button[data-action]") ? close : null);
  await h.ids.app.listeners.click({ target: close });
  assert.equal(h.calls.at(-1).command, "compare_close", "told already, it closes");
});

// Item 11: the Order Planner keeps each row's Order Qty as it is typed (`ORDERQ`, L10747). A
// search typed after it sends the quantity first, so the list drawn again still shows it.
test("a live search first sends the quantity typed in another flush form", async () => {
  const h = harness({ order_typed: '<span id="order-typed" hidden></span>', order_search_live: '<div id="order-groups"></div>' });
  await tick(0);
  const plan = element({
    tagName: "FORM", isConnected: true, values: { qty_1: "7" },
    dataset: { live: "order_typed", target: "order-typed", payload: "terms", action: "order_add", flush: "" },
  });
  const search = element({
    tagName: "FORM", isConnected: true, values: { q: "lim" },
    dataset: { live: "order_search_live", target: "order-groups", payload: "terms", action: "order_search", flush: "" },
  });
  const qty = { name: "qty_1", dataset: {}, closest: () => plan };
  const box = { name: "q", dataset: {}, closest: () => search };
  const commands = () => h.calls.map((c) => c.command).filter((c) => c !== "start");
  // The search was typed first and the quantity after it: the search's pause ends first.
  h.view.listeners.input({ target: box });
  await tick(100);
  h.view.listeners.input({ target: qty });
  await tick(400);
  assert.deepEqual(commands(), ["order_typed", "order_search_live"]);
  assert.equal(h.calls[1].args.terms.qty_1, "7");
});

test("an error shows as a toast over a dialog or the screen, and a new refusal replaces the last", async () => {
  const refusal = "Each line needs a whole quantity above zero and a rate in rupees.";
  const second = "Enter a valid bill date.";
  let message = refusal;
  const h = harness({ sale_edit_save: () => { throw message; } });
  await tick(0);
  const form = element({ tagName: "FORM", values: { intent: "save" }, dataset: { action: "sale_edit_save", payload: "terms" } });

  h.ids.overlay.classList.add("show");
  h.ids.overlay.listeners.submit({ target: form, preventDefault() {} });
  await tick(0);
  assert.equal(h.ids.toasts.children.length, 1);
  assert.equal(h.ids.toasts.children[0].textContent, refusal);
  assert.equal(h.ids.toasts.children[0].attributes.role, "alert");
  assert.equal(h.ids.toasts.children[0].className, "toast warn");

  message = second;
  h.ids.overlay.classList.remove("show");
  h.ids.overlay.listeners.submit({ target: form, preventDefault() {} });
  await tick(0);
  assert.equal(h.ids.toasts.children.length, 1, "the new refusal replaces the previous one");
  assert.equal(h.ids.toasts.children[0].textContent, second);
  assert.equal(h.ids.toasts.children[0].attributes.role, "alert");
});

// J: Android's Back key asks the page (`window.almBack`): a dialog closes as Esc closes it, else
// the screen before this one comes back; on the first screen it says no, so the app goes to the
// background instead of closing with an order cart open.
test("Back closes a dialog, goes back a screen at a time, and says no on the first", async () => {
  const h = harness({
    screen: (args) => `tab:${args.tab}|acct:trial · Owner`,
    supplier_close: "tab:suppliers|acct:trial · Owner",
    print_open: "tab:estimate|acct:trial · Owner",
    invoice_close: "tab:sales|acct:trial · Owner",
    switch_account: "tab:counter|acct:trial-b · Manager",
  });
  await tick(0);
  let shown = "";
  Object.defineProperty(h.view, "innerHTML", { set(html) { shown = html; }, get() { return shown; } });
  const part = (key) => shown.split("|").find((p) => p.startsWith(key))?.slice(key.length);
  h.view.querySelector = (s) => {
    if (s === "#screen-nav") return { content: {}, dataset: { tab: part("tab:") } };
    if (s === "#screen-session") return { dataset: { account: part("acct:"), authority: "", dot: "" } };
    return null;
  };
  const press = async (action, data = {}) => {
    const button = element({ dataset: { action, ...data } });
    button.closest = (s) => (s.includes("button[data-action]") ? button : null);
    await h.ids.app.listeners.click({ target: button });
    await tick(0);
  };
  const go = (tab) => press("screen", { tab });
  const back = async () => {
    const answer = h.window.almBack();
    await tick(0);
    return answer;
  };
  const screens = () => h.calls.filter((c) => c.command === "screen").map((c) => c.args.tab);
  await go("counter");
  await go("sales");
  await go("order");
  assert.equal(await back(), true);
  assert.equal(await back(), true);
  assert.deepEqual(screens(), ["counter", "sales", "order", "sales", "counter"]);
  assert.equal(h.window.almBack(), false, "the first screen: the app goes to the background");

  // The saved bill is a dialog in the HTML: once Close shows Sales again, Back shows Counter.
  await go("sales");
  await press("print_open", { q: "estimate", id: "1" });
  await press("invoice_close");
  assert.equal(await back(), true);
  assert.deepEqual(screens().slice(-1), ["counter"], "not the bill Close just closed");
  assert.equal(h.window.almBack(), false);

  // A dialog: Back takes Esc's path, and the screen stays.
  const close = element({ dataset: { action: "supplier_close" } });
  h.ids.overlay.querySelector = (selector) => (selector === ".modal .x[data-action]" ? close : null);
  h.ids.overlay.classList.add("show");
  assert.equal(await back(), true);
  assert.deepEqual(h.calls.slice(-1).map((c) => c.command), ["supplier_close"]);
  h.ids.overlay.classList.remove("show");

  // DEC-034: the history belongs to the session and role. After an account switch Back sends
  // the app to the background instead of walking the Manager through the Owner's screens.
  await go("sales");
  await go("reports");
  await press("switch_account");
  assert.equal(h.window.almBack(), false);
  assert.deepEqual(screens().slice(-2), ["sales", "reports"]);
});

// K: typing over a picked name drops the pick's hidden id (the HTML's autocomplete does), so a
// payment or bill never goes to the customer picked before; the visible fields stay.
test("typing in a search box after a pick clears the hidden fields the pick filled", async () => {
  const h = harness({ receipt_customer_search: "<button data-fill>opt</button>" });
  await tick(0);
  const boxes = {
    customer: { type: "hidden", value: "" },
    customer_q: { type: "text", value: "Ann" },
    address: { type: "text", value: "" },
  };
  const form = { tagName: "FORM", dataset: {}, elements: { namedItem: (name) => boxes[name] } };
  const { input, buttons: [option], click } = searchWidget(h, {
    name: "customer_q", value: "Ann", dataset: { search: "receipt_customer_search" },
  }, ["customer=c-ann&customer_q=Ann%20Rao&address=Lane%201"], form);
  const autobox = input.closest(".autobox");
  input.closest = (s) => (s === ".autobox" ? autobox : s === "form" ? form : null);
  h.ids.view.listeners.input({ target: input });
  await tick(200);
  await click(option);
  assert.equal(boxes.customer.value, "c-ann");
  input.value = "Bina";
  h.ids.view.listeners.input({ target: input });
  assert.equal(boxes.customer.value, "", "the earlier pick's id is dropped");
  assert.equal(boxes.address.value, "Lane 1", "a visible field it filled stays as shown");
});

// Review 5: New Bill's header (data-live, data-flush, its fragment #bill-body outside it) sends
// what is typed in its customer, date and loading boxes, so Post and the Owner review never
// take the saved header for the one shown.
function billHeader(h, values) {
  const header = element({
    tagName: "FORM", isConnected: true, values,
    dataset: { action: "bill_header", payload: "header", live: "bill_header_live", target: "bill-body", flush: "" },
  });
  const body = element({ outerHTML: "old", contains: () => false });
  h.document.getElementById = ((get) => (id) => (id === "bill-body" ? body : get(id)))(h.document.getElementById);
  return { header, body };
}

test("a name typed over the customer Rust drew goes to Rust as typed, live and on Save", async () => {
  const h = harness({ bill_customer_search: "", bill_header_live: '<div id="bill-body">new</div>', bill_header: "<p>bill</p>" });
  await tick(0);
  const values = { customer: "c-ann", customer_q: "Bina", date: "2025-05-01", loading: "0" };
  const { header, body } = billHeader(h, values);
  const { input } = searchWidget(h, {
    name: "customer_q", value: "Bina", dataset: { search: "bill_customer_search" }, form: header,
  }, [], header);
  h.ids.view.listeners.input({ target: input });
  await tick(320);
  const sent = h.calls.filter((c) => c.command !== "start");
  assert.deepEqual(sent.map((c) => c.command), ["bill_customer_search", "bill_header_live"]);
  assert.deepEqual(sent[1].args, { header: { ...values, _changed: "customer_q" } }, "the id Rust drew stays beside the name");
  assert.equal(body.outerHTML, '<div id="bill-body">new</div>');
  header.values = { ...values, intent: "save" };
  await h.view.listeners.submit({ target: header, preventDefault() {} });
  assert.deepEqual(h.calls.at(-1), { command: "bill_header", args: { header: { ...values, intent: "save" } } });
});

for (const action of ["bill_crate_add", "screen"]) {
  test(`a customer, date or loading charge typed just before ${action} goes first, once`, async () => {
    const h = harness({ bill_customer_search: "", bill_header_live: '<div id="bill-body">new</div>' });
    await tick(0);
    const values = { customer: "c-ann", customer_q: "Ann Rao", date: "2025-05-01", loading: "0" };
    const { header } = billHeader(h, values);
    const { input: customer } = searchWidget(h, {
      name: "customer_q", value: "Bina", dataset: { search: "bill_customer_search" }, form: header,
    }, [], header);
    const date = element({ name: "date", form: header });
    // In #bill-body, outside the form tag: form="bill-header".
    const loading = element({ name: "loading", form: header });
    for (const [box, typed] of [[customer, { customer_q: "Bina" }], [date, { date: "2025-05-02" }], [loading, { loading: "5" }]]) {
      h.calls.length = 0;
      header.values = { ...values, ...typed };
      h.ids.view.listeners.input({ target: box });
      if (action === "screen") {
        const review = element({ dataset: { action: "screen", tab: "review" } });
        review.closest = (s) => (s.includes("button[data-action]") ? review : null);
        await h.ids.app.listeners.click({ target: review });
      } else {
        const crate = element({ tagName: "FORM", values: { quantity: "1" }, dataset: { action, payload: "line" } });
        await h.view.listeners.submit({ target: crate, preventDefault() {} });
      }
      await tick(300);
      const sent = h.calls.filter((c) => !c.command.endsWith("_search"));
      assert.deepEqual(sent.map((c) => c.command), ["bill_header_live", action], box.name);
      assert.deepEqual(sent[0].args, { header: { ...header.values, _changed: box.name } }, box.name);
    }
  });
}

test("a header reply that comes back after the bill was drawn again is dropped", async () => {
  const pending = [];
  const h = harness({ bill_header_live: () => new Promise((done) => pending.push(done)) });
  await tick(0);
  const { header, body } = billHeader(h, { customer: "c-ann", customer_q: "Ann Rao", date: "2025-05-02", loading: "0" });
  h.ids.view.listeners.input({ target: element({ name: "date", form: header }) });
  await tick(270);
  // A pick has submitted the header meanwhile, and the bill was drawn again.
  header.isConnected = false;
  pending[0]('<div id="bill-body">late</div>');
  await tick(0);
  assert.equal(body.outerHTML, "old");
  header.isConnected = true;
  h.ids.view.listeners.input({ target: element({ name: "date", form: header }) });
  await tick(270);
  pending[1]('<div id="bill-body">new</div>');
  await tick(0);
  assert.equal(body.outerHTML, '<div id="bill-body">new</div>');
});

test("a name typed in the GST form or the crate builder sends only its search; Edit Bill's also its form", async () => {
  const h = harness({ gst_customer_search: "", bill_crate_item_search: "", sale_edit_customer_search: "",
    sale_edit_live: '<div id="edit-items"></div>' });
  await tick(0);
  // Edit Bill's customer box sits outside the items it draws again (as New Bill's header).
  const editItems = element({ contains: () => false });
  h.document.getElementById = ((get) => (id) => (id === "edit-items" ? editItems : get(id)))(h.document.getElementById);
  for (const [search, name, dataset] of [
    ["gst_customer_search", "pick_q", { live: "gst_live", target: "gst-lines" }],
    ["bill_crate_item_search", "product_q_0", { live: "bill_crate_live", target: "crate-builder" }],
    ["sale_edit_customer_search", "customer_q", { live: "sale_edit_live", target: "edit-items", flush: "" }],
  ]) {
    const form = element({ tagName: "FORM", isConnected: true, values: { [name]: "Bi" }, dataset });
    const { input } = searchWidget(h, { name, value: "Bi", dataset: { search }, form }, [], form);
    h.ids.view.listeners.input({ target: input });
    await tick(320);
  }
  assert.deepEqual(h.calls.map((c) => c.command).filter((c) => c !== "start"),
    ["gst_customer_search", "bill_crate_item_search", "sale_edit_customer_search", "sale_edit_live"]);
  assert.equal(h.calls.find((c) => c.command === "sale_edit_live").args.customer_q, "Bi");
});

test("a data-upper box shows what is typed in capitals, keeping the caret, before the live update", async () => {
  const target = { outerHTML: "old" };
  const h = harness({ gst_live: '<div id="gst-lines">new</div>' });
  h.document.getElementById = ((get) => (id) => (id === "gst-lines" ? target : get(id)))(
    h.document.getElementById,
  );
  const form = { isConnected: true, values: {}, dataset: { live: "gst_live", target: "gst-lines", payload: "terms" } };
  const caret = [];
  const input = {
    name: "gstin",
    value: "27aaap",
    selectionStart: 3,
    selectionEnd: 3,
    dataset: { upper: "" },
    setSelectionRange(start, end) { caret.push([start, end]); },
    closest: (s) => (s === "form[data-live]" ? form : null),
  };
  form.values = { get gstin() { return input.value; } };
  h.ids.view.listeners.input({ target: input });
  assert.equal(input.value, "27AAAP");
  assert.deepEqual(caret, [[3, 3]]);
  await tick(320);
  const live = h.calls.filter((c) => c.command === "gst_live");
  assert.deepEqual(live[0].args, { terms: { gstin: "27AAAP", _changed: "gstin" } });
  const plain = { name: "customer", value: "abc", dataset: {}, closest: () => null };
  h.ids.view.listeners.input({ target: plain });
  assert.equal(plain.value, "abc", "only a data-upper box");
});

test("Alt+N presses the control Rust marks data-alt-key=n, also where Option+N types another key", async () => {
  const h = harness({ bill_new: "<p>bill</p>" });
  await tick(0);
  const button = element({ tagName: "BUTTON", dataset: { action: "bill_new", from: "counter", altKey: "n" } });
  h.document.querySelector = (selector) => (selector === '[data-alt-key="n"][data-action]' ? button : null);
  const press = (extra) => {
    const event = { key: "˜", code: "KeyN", altKey: true, target: element(), preventDefault() { this.prevented = true; }, ...extra };
    h.document.listeners.keydown(event);
    return event;
  };
  const event = press();
  await tick(0);
  assert.equal(event.prevented, true);
  assert.deepEqual(h.calls.filter((c) => c.command === "bill_new").map((c) => c.args), [{ from: "counter" }]);
  press({ ctrlKey: true });
  press({ altKey: false, key: "n" });
  press({ code: "KeyM", key: "µ" });
  await tick(0);
  assert.equal(h.calls.filter((c) => c.command === "bill_new").length, 1, "only Alt+N, alone");
  // Review 2, point 2: over an open dialog it does nothing, and types no "˜" in the box.
  h.ids.overlay.classList.add("show");
  const over = press();
  await tick(0);
  assert.equal(over.prevented, true);
  assert.equal(h.calls.filter((c) => c.command === "bill_new").length, 1, "the dialog stays");
});

// Review 2, point 3: Receive Payment's pick only fills the boxes (L5883-5886) and sends the
// form's live update, which draws the balance line: nothing draws the page again, so the focus
// and an amount typed meanwhile stay.
test("a pick without an intent fills the boxes and sends only its form's live update", async () => {
  const h = harness({
    receipt_customer_search: "<button data-fill>opt</button>",
    receipt_live: '<div id="receipt-balance">₹70</div>',
  });
  await tick(0);
  const boxes = {
    customer: { type: "hidden", value: "" },
    customer_q: { type: "text", value: "Syn" },
    amount: { type: "text", value: "500" },
  };
  const balance = { outerHTML: "old" };
  h.document.getElementById = ((get) => (id) => (id === "receipt-balance" ? balance : get(id)))(
    h.document.getElementById,
  );
  const form = {
    tagName: "FORM",
    isConnected: true,
    dataset: { action: "receipt_save", payload: "terms", live: "receipt_live", target: "receipt-balance", flush: "" },
    elements: { namedItem: (name) => boxes[name] },
    get values() {
      return Object.fromEntries(Object.entries(boxes).map(([name, box]) => [name, box.value]));
    },
  };
  const { input, buttons: [option], click } = searchWidget(h, {
    name: "customer_q", value: "Syn", dataset: { search: "receipt_customer_search" },
  }, ["customer=batch1-customer&customer_q=Synthetic%20Customer"], form);
  h.ids.view.listeners.input({ target: input });
  await tick(200);
  await click(option);
  await tick(0);
  assert.deepEqual(h.calls.map((c) => c.command).filter((c) => c !== "start"),
    ["receipt_customer_search", "receipt_live"]);
  assert.deepEqual(h.calls.find((c) => c.command === "receipt_live").args, {
    terms: { customer: "batch1-customer", customer_q: "Synthetic Customer", amount: "500", _changed: "customer_q" },
  });
  assert.equal(balance.outerHTML, '<div id="receipt-balance">₹70</div>');
  assert.equal(boxes.amount.value, "500");
});

// Review 1 item 2: a reply of several parts replaces each by its id; the date box typed in sits
// outside them, so it is neither replaced nor focused again (which would restart its entry).
test("a live reply of several parts replaces each part by id and leaves the typed date box alone", async () => {
  const h = harness({ gst_live: '<div id="gst-gstin-note">note</div><div id="gst-lines">lines</div>' });
  h.document.createElement = (tag) => tag !== "template" ? element({ remove() {}, setAttribute() {} }) : {
    set innerHTML(html) {
      const parts = [...html.matchAll(/<div id="([^"]+)">([^<]*)<\/div>/g)];
      this.content = { children: parts.map(([outer, id]) => ({ id, outer })) };
    },
  };
  const replaced = [];
  const old = (id) => ({ id, outerHTML: "old", replaceWith(part) { replaced.push([id, part.outer]); } });
  const lines = old("gst-lines");
  const note = old("gst-gstin-note");
  const form = { isConnected: true, values: { date: "2026-11-11" }, dataset: { live: "gst_live", target: "gst-lines", payload: "terms" } };
  let focused = 0;
  const date = element({
    id: "gst-date", name: "date", type: "date", value: "2026-11-11", selectionStart: null,
    focus() { focused += 1; }, closest: (s) => (s === "form[data-live]" ? form : null),
  });
  h.document.getElementById = ((get) => (id) =>
    ({ "gst-lines": lines, "gst-gstin-note": note, "gst-date": date })[id] ?? get(id))(h.document.getElementById);
  h.document.activeElement = date;
  h.ids.view.listeners.input({ target: date });
  await tick(320);
  assert.deepEqual(replaced, [
    ["gst-gstin-note", '<div id="gst-gstin-note">note</div>'],
    ["gst-lines", '<div id="gst-lines">lines</div>'],
  ]);
  assert.equal(lines.outerHTML, "old", "the parts replace their own elements, not the whole target");
  assert.equal(focused, 0, "the date box was not replaced, so it is not focused again");
  assert.equal(date.value, "2026-11-11");
});

// Review 2, point 1: a form whose first submit button is disabled has no Enter, in its date box
// and select too (Chrome presses the next submit button there); other forms keep theirs.
test("Enter in a box of a form whose first submit button is disabled presses nothing", async () => {
  const h = harness({});
  await tick(0);
  const enter = (tagName, first, extra = {}) => {
    const form = { elements: [{ type: "hidden" }, { type: "submit", disabled: first }, { type: "submit" }] };
    const event = {
      key: "Enter", target: element({ tagName, form, ...extra }),
      preventDefault() { this.prevented = true; },
    };
    h.document.listeners.keydown(event);
    return Boolean(event.prevented);
  };
  assert.equal(enter("INPUT", true, { type: "date" }), true, "a date box");
  assert.equal(enter("SELECT", true), true, "a select");
  assert.equal(enter("INPUT", false, { type: "date" }), false, "a form whose Enter submits");
  assert.equal(enter("TEXTAREA", true), false, "a new line");
  assert.equal(enter("BUTTON", true), false, "a pressed button");
});

async function until(check, limit = 3000) {
  const end = Date.now() + limit;
  while (Date.now() < end) {
    if (check()) return;
    await tick(20);
  }
  assert.ok(check(), "timed out waiting for condition");
}

test("two waiting bill lines flush once each in order before Save with no endless loop", async () => {
  const order = [];
  const h = harness({
    bill_live: (args) => { order.push(`line:${args.terms.line}:${args.terms.qty}`); return '<div id="bill-body"></div>'; },
    bill_header: () => { order.push("save"); return "<p>saved</p>"; },
  });
  await tick(0);
  const line = (n, qty) => element({
    tagName: "FORM", isConnected: true, values: { line: n, qty },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms", action: "bill_quantity" },
  });
  const l1 = line("1", "3");
  const l2 = line("2", "4");
  const header = element({ tagName: "FORM", values: { intent: "save" }, dataset: { action: "bill_header", payload: "header" } });

  h.view.listeners.input({ target: element({ id: "bill-qty-1", name: "qty", value: "3", form: l1 }) });
  h.view.listeners.input({ target: element({ id: "bill-qty-2", name: "qty", value: "4", form: l2 }) });
  await h.view.listeners.submit({ target: header, preventDefault() {} });
  await until(() => order.includes("save"));

  assert.deepEqual(order, ["line:1:3", "line:2:4", "save"]);
});

test("a refused line blocks other controls and refocuses the bad box, while drop controls still work", async () => {
  const refusal = "Quantity must be a positive whole number.";
  const h = harness({
    bill_live: (args) => {
      if (args.terms.qty === "2.5" || args.terms.qty === "") throw refusal;
      return '<div id="bill-body"></div>';
    },
    bill_header: "<p>saved</p>",
    bill_add: "<p>added</p>",
    bill_crate_add: "<p>crate</p>",
    bill_crate_build: "<p>builder</p>",
    bill_remove: "<p>removed</p>",
    bill_fresh: "<p>fresh</p>",
    screen: "<p>screen</p>",
    sale_edit_close: "<p>closed</p>",
  });
  await tick(0);
  let events = [];
  const makeLine = (n, qty) => {
    const form = element({
      tagName: "FORM", isConnected: true, values: { line: n, qty },
      dataset: { live: "bill_live", target: "bill-body", payload: "terms", action: "bill_quantity" },
    });
    const box = element({
      id: `bill-qty-${n}`, name: "qty", value: qty, form,
      focus() { events.push(`focus:${n}`); h.document.activeElement = box; },
      select() { events.push(`select:${n}`); },
    });
    return { form, box };
  };
  const l1 = makeLine("1", "");
  const l2 = makeLine("2", "1");

  // Emptied box: refused silently while typing, toast shown only when a control is pressed.
  h.view.listeners.input({ target: l1.box });
  await until(() => h.calls.some((c) => c.command === "bill_live"));
  await tick(20);
  assert.equal(h.ids.toasts.children.length, 0, "empty box shows no toast yet");
  const review = element({ dataset: { action: "screen", tab: "review" } });
  review.closest = (s) => (s.includes("button[data-action]") ? review : null);
  await h.ids.app.listeners.click({ target: review });
  assert.equal(h.ids.toasts.children.at(-1).textContent, refusal);
  assert.deepEqual(events, ["focus:1", "select:1"]);

  // Now type 2.5: every non-drop control is blocked and refocuses + selects line 1.
  l1.box.value = "2.5";
  l1.form.values.qty = "2.5";
  h.view.listeners.input({ target: l1.box });
  await until(() => h.calls.filter((c) => c.command === "bill_live").length === 2);
  await until(() => h.ids.toasts.children.length === 1 && h.ids.toasts.children[0].textContent === refusal);
  const blockedCalls = h.calls.filter((c) => !["start", "bill_live"].includes(c.command));
  assert.equal(blockedCalls.length, 0);

  const clickBtn = (dataset, form) => {
    const btn = element({ tagName: "BUTTON", dataset, closest: (s) => (s.includes("button[data-action]") ? btn : s === "form" ? form : null) });
    return h.ids.app.listeners.click({ target: btn });
  };
  const submitForm = (action, submitter) => {
    const f = element({ tagName: "FORM", values: {}, dataset: { action, payload: "terms" } });
    return h.view.listeners.submit({ target: f, submitter, preventDefault() {} });
  };
  for (const [label, runControl] of [
    ["Save", () => submitForm("bill_header")],
    ["Set customer", () => submitForm("bill_header", element({ dataset: {} }))],
    ["Add item", () => submitForm("bill_add")],
    ["Add crate", () => submitForm("bill_crate_add")],
    ["Build crate", () => clickBtn({ action: "bill_crate_build" })],
    ["Remove other line", () => clickBtn({ action: "bill_remove", id: "2", drop: "self" }, l2.form)],
    ["Owner review", () => clickBtn({ action: "screen", tab: "review" })],
  ]) {
    events = [];
    const before = h.calls.length;
    await runControl();
    await tick(0);
    assert.equal(h.calls.length, before, `${label} must be blocked`);
    assert.equal(h.ids.toasts.children.at(-1).textContent, refusal, label);
    assert.deepEqual(events, ["focus:1", "select:1"], label);
  }

  // Controls that throw the line/screen away still go through.
  for (const [label, command, runAllowed] of [
    ["Remove that line", "bill_remove", () => clickBtn({ action: "bill_remove", id: "1", drop: "self" }, l1.form)],
    ["Clear", "bill_fresh", () => clickBtn({ action: "bill_fresh", drop: "" })],
    ["Dialog close", "sale_edit_close", () => clickBtn({ action: "sale_edit_close", drop: "" })],
    ["Menu nav", "screen", () => clickBtn({ action: "screen", tab: "sales", drop: "" })],
  ]) {
    const before = h.calls.length;
    await runAllowed();
    assert.equal(h.calls.length, before + 1, `${label} must go through`);
    assert.equal(h.calls.at(-1).command, command, label);
  }
});

test("_changed keeps every edited box in last-edited-last order, including on direct submit", async () => {
  const h = harness({ bill_live: '<div id="bill-body"></div>', bill_quantity: "<p>set</p>" });
  await tick(0);
  const form = element({
    tagName: "FORM", isConnected: true, values: { line: "1", unit: "Piece", rate: "9", qty: "4" },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms", action: "bill_quantity" },
  });
  const box = (name) => element({ id: `bill-${name}-1`, name, value: form.values[name], form });
  h.view.listeners.input({ target: box("rate") });
  h.view.listeners.input({ target: box("qty") });
  h.view.listeners.input({ target: box("rate") });
  await until(() => h.calls.some((c) => c.command === "bill_live"));
  assert.equal(h.calls.at(-1).args.terms._changed, "qty rate");

  // Pending edits sent with a form's own submit carry _changed too.
  h.view.listeners.input({ target: box("unit") });
  h.view.listeners.input({ target: box("rate") });
  await h.view.listeners.submit({ target: form, preventDefault() {} });
  assert.equal(h.calls.at(-1).command, "bill_quantity");
  assert.equal(h.calls.at(-1).args.terms._changed, "unit rate");
});

test("text typed between a button press and the new page is restored only to the same row, reopening search", async () => {
  let resolveAction;
  const h = harness({
    bill_live: '<div id="bill-body"></div>',
    bill_header: () => new Promise((done) => { resolveAction = done; }),
    bill_item_search: "<button data-fill>opt</button>",
  });
  await tick(0);
  const makeBox = (id, name, value, form, extra = {}) => element({
    id, name, value, form, selectionStart: value.length, selectionEnd: value.length,
    focus() { h.document.activeElement = this; },
    setSelectionRange(start, end) { this.selectionStart = start; this.selectionEnd = end; },
    ...extra,
  });
  const makeForm = (product, values) => {
    const f = element({ tagName: "FORM", isConnected: true, values, dataset: { product, action: "bill_add" } });
    return f;
  };
  let curForm = makeForm("p1", { qty: "1" });
  let curBox = makeBox("row-box", "qty", "1", curForm);
  let searchForm = makeForm("search", { product_q: "" });
  const { input: searchBox, list } = searchWidget(h, {
    id: "item-q", name: "product_q", value: "", dataset: { search: "bill_item_search" }, form: searchForm,
    selectionStart: 0, selectionEnd: 0, setSelectionRange() {},
  }, ["product=1"], searchForm);
  const getMap = { "row-box": curBox, "item-q": searchBox };
  h.document.getElementById = ((get) => (id) => getMap[id] ?? get(id))(h.document.getElementById);

  const btn = element({ tagName: "BUTTON", dataset: { action: "bill_header" }, closest: (s) => (s.includes("button[data-action]") ? btn : null) });
  const pending = h.ids.app.listeners.click({ target: btn });
  // Type after the press while the reply is in flight.
  curBox.value = "9";
  curBox.selectionStart = 1;
  curBox.selectionEnd = 1;
  h.view.listeners.input({ target: curBox });
  searchBox.value = "lim";
  searchBox.selectionStart = 3;
  searchBox.selectionEnd = 3;
  h.document.activeElement = searchBox;
  h.view.listeners.input({ target: searchBox });

  // New page swaps the DOM elements when innerHTML is assigned.
  const nextRowForm = makeForm("p1", { qty: "1" });
  const nextRowBox = makeBox("row-box", "qty", "1", nextRowForm);
  const nextSearchForm = makeForm("search", { product_q: "" });
  const nextSearch = searchWidget(h, {
    id: "item-q", name: "product_q", value: "", dataset: { search: "bill_item_search" }, form: nextSearchForm,
    selectionStart: 0, selectionEnd: 0, setSelectionRange() {},
  }, ["product=1"], nextSearchForm);
  let swap = () => { getMap["row-box"] = nextRowBox; getMap["item-q"] = nextSearch.input; };
  Object.defineProperty(h.view, "innerHTML", { set() { swap(); }, get() { return ""; } });
  resolveAction("<p>next</p>");
  await pending;
  await until(() => nextSearch.list.classList.contains("show"));
  assert.equal(nextRowBox.value, "9", "restored to matching row");
  assert.equal(nextSearch.input.value, "lim", "restored to search box");
  assert.equal(nextSearch.list.classList.contains("show"), true, "focused search box reopens suggestions");
  assert.equal(list.classList.contains("show"), false);

  // If another product stands in that row on the new page, the typed text is NOT put there.
  const pending2 = h.ids.app.listeners.click({ target: btn });
  nextRowBox.value = "7";
  h.view.listeners.input({ target: nextRowBox });
  const differentForm = makeForm("p2", { qty: "1" });
  const differentBox = makeBox("row-box", "qty", "1", differentForm);
  swap = () => { getMap["row-box"] = differentBox; };
  resolveAction("<p>other</p>");
  await pending2;
  assert.equal(differentBox.value, "1", "never restored onto a different row");
});

test("data-keep boxes survive live replies until the form is submitted and redrawn", async () => {
  const h = harness({ sale_edit_live: '<div id="edit-items"></div>', sale_edit_save: "<p>saved</p>" });
  await tick(0);
  const form = element({
    tagName: "FORM", isConnected: true, values: { qty_0: "2", add_qty: "5" },
    dataset: { live: "sale_edit_live", target: "edit-items", payload: "terms", action: "sale_edit_save" },
  });
  let addQty = element({ id: "edit-add-qty", name: "add_qty", value: "5", dataset: { keep: "" }, form });
  const qty0 = element({ id: "edit-qty-0", name: "qty_0", value: "2", form });
  const target = {
    contains: (node) => node === addQty || node === qty0,
    set outerHTML(_) { addQty = element({ id: "edit-add-qty", name: "add_qty", value: "1", dataset: { keep: "" }, form }); },
  };
  h.document.getElementById = ((get) => (id) =>
    id === "edit-items" ? target : id === "edit-add-qty" ? addQty : id === "edit-qty-0" ? qty0 : get(id))(h.document.getElementById);

  h.ids.overlay.listeners.input({ target: addQty });
  h.ids.overlay.listeners.input({ target: qty0 });
  await until(() => h.calls.filter((c) => c.command === "sale_edit_live").length === 1);
  assert.equal(addQty.value, "5", "data-keep restores the typed value after live reply");

  // Second live reply still keeps it because took() did not drop data-keep from unsent.
  h.ids.overlay.listeners.input({ target: qty0 });
  await until(() => h.calls.filter((c) => c.command === "sale_edit_live").length === 2);
  assert.equal(addQty.value, "5", "still kept across subsequent live replies");

  // Submitting and drawing a new page clears it.
  await h.ids.overlay.listeners.submit({ target: form, preventDefault() {} });
  addQty.value = "1";
  h.ids.overlay.listeners.input({ target: qty0 });
  await until(() => h.calls.filter((c) => c.command === "sale_edit_live").length === 3);
  assert.equal(addQty.value, "1", "cleared once the form was submitted");
});

test("data-focus takes focus on the new page inside the active root", async () => {
  const h = harness({ bill_add: "<p>added</p>" });
  await tick(0);
  const qty = element({ id: "bill-qty-1", focus() { h.document.activeElement = qty; } });
  h.view.querySelector = (s) => (s === "[data-focus]" ? qty : s === "#screen-modal" ? null : { content: {}, dataset: {} });
  const form = element({ tagName: "FORM", values: {}, dataset: { action: "bill_add" } });
  await h.view.listeners.submit({ target: form, preventDefault() {} });
  await tick(0);
  assert.equal(h.document.activeElement, qty);
});

test("a whole selection stays whole through a live reply even when the text is reformatted", async () => {
  const h = harness({ bill_live: '<div id="bill-body"></div>' });
  await tick(0);
  const form = element({
    tagName: "FORM", isConnected: true, values: { line: "1", rate: "50", qty: "1" },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms" },
  });
  const box = (id, name, value, start, end) => element({
    id, name, value, selectionStart: start, selectionEnd: end,
    focus() { h.document.activeElement = this; },
    setSelectionRange(s, e) { this.selectionStart = s; this.selectionEnd = e; },
    closest: (s) => (s === "form[data-live]" ? form : null),
  });
  const rate = box("bill-rate-1", "rate", "50", 2, 2);
  const before = box("bill-qty-1", "qty", "1", 0, 1);
  const after = box("bill-qty-1", "qty", "1.00", 0, 0);
  const target = { set outerHTML(_) { h.document.activeElement = null; } };
  h.document.getElementById = ((get) => (id) =>
    id === "bill-body" ? target : id === "bill-qty-1" ? after : get(id))(h.document.getElementById);
  h.ids.view.listeners.input({ target: rate });
  // Tab into qty (which selects all of "1") before the live reply for rate lands.
  h.document.activeElement = before;
  await until(() => after.selectionEnd === 4);
  assert.equal(after.selectionStart, 0);
  assert.equal(after.selectionEnd, 4, "selection covers the whole reformatted value");
});

test("slow live replies do not pile up behind one form: at most one running and one waiting", async () => {
  const t0 = Date.now();
  const log = [];
  let running = 0;
  let most = 0;
  const h = harness({
    bill_live: async (a) => {
      running += 1;
      most = Math.max(most, running);
      log.push(["live " + a.terms.qty, Date.now() - t0]);
      await tick(900);
      running -= 1;
      return '<div id="bill-body"></div>';
    },
    bill_header: () => {
      log.push(["SAVE", Date.now() - t0]);
      return "<p>saved</p>";
    },
  });
  await tick(10);
  const line = element({
    tagName: "FORM", isConnected: true, values: { line: "1", qty: "" },
    dataset: { live: "bill_live", target: "bill-body", payload: "terms", action: "bill_quantity" },
  });
  const header = element({
    tagName: "FORM", values: { intent: "save" },
    dataset: { action: "bill_header", payload: "header" },
  });
  for (let i = 1; i <= 10; i++) {
    line.values.qty = String(i);
    h.view.listeners.input({
      target: element({ id: "bill-qty-1", name: "qty", value: String(i), form: line, closest: () => line }),
    });
    await tick(300);
  }
  const pressed = Date.now() - t0;
  await h.view.listeners.submit({ target: header, preventDefault() {} });
  await until(() => log.some((l) => l[0] === "SAVE"), 8000);
  const save = log.find((l) => l[0] === "SAVE");
  const lives = log.filter((l) => l[0] !== "SAVE");
  assert.equal(most, 1, "requests run one at a time");
  assert.equal(lives.at(-1)[0], "live 10", "last figure always reaches Rust before Save");
  assert.ok(lives.length <= 5, `expected <= 5 live requests, got ${lives.length}`);
  assert.ok(save[1] - pressed <= 2000, `Save waited ${save[1] - pressed} ms`);
});

test("a guarded dialog marked data-dirty asks after another dialog was open and Keep editing keeps every box", async () => {
  const h = harness({});
  await tick(0);
  const d = guardedDialog(h, "sale_edit");
  // Simulate another guarded dialog having been open in between.
  d.form.dataset.guard = "crate_builder";
  await d.open();
  d.form.dataset.guard = "sale_edit";
  d.form.dataset.dirty = "";
  await d.open();
  assert.deepEqual(d.commands(), ["sale_edit_edit", "sale_edit_edit"]);
  await d.esc();
  assert.equal(d.shown.question, d.question, "data-dirty triggers discard question even with no new input");
  assert.equal(d.form.hidden, true, "form is only hidden, keeping every typed value");
  await d.esc();
  assert.equal(d.shown.question, null, "Esc on question keeps editing");
  assert.equal(d.form.hidden, false);
  await h.ids.app.listeners.click({ target: d.no });
  assert.equal(d.shown.question, null);
  assert.deepEqual(d.commands(), ["sale_edit_edit", "sale_edit_edit"]);
});

test("a FIELD refusal scrolls, focuses and selects the wrong box even after another box is edited or emptied", async () => {
  const msg = "Each line needs a whole quantity above zero and a rate in rupees.";
  const h = harness({
    sale_edit_live: (args) => {
      if (args.terms.qty_0 === "2.5") throw `FIELD\tedit-qty-0\t${msg}`;
      return '<div id="edit-items"></div>';
    },
    sale_edit_save: () => { throw `FIELD\tedit-qty-0\t${msg}`; },
  });
  await tick(0);
  const form = element({
    tagName: "FORM", isConnected: true, values: { qty_0: "2.5", note: "back gate" },
    dataset: { live: "sale_edit_live", target: "edit-items", payload: "terms", action: "sale_edit_save" },
  });
  const events = [];
  const qty = element({
    id: "edit-qty-0", name: "qty_0", value: "2.5", form,
    scrollIntoView() { events.push("scroll:qty"); },
    focus() { events.push("focus:qty"); h.document.activeElement = qty; },
    select() { events.push("select:qty"); },
  });
  const note = element({
    id: "edit-bill-note", name: "note", value: "", form,
    scrollIntoView() { events.push("scroll:note"); },
    focus() { events.push("focus:note"); h.document.activeElement = note; },
    select() { events.push("select:note"); },
  });
  h.document.getElementById = ((get) => (id) =>
    id === "edit-qty-0" ? qty : id === "edit-bill-note" ? note : get(id))(h.document.getElementById);

  // Last box edited is empty ("note"), while the wrong box ("edit-qty-0") still holds "2.5":
  // the toast must still show when the live reply refuses.
  h.ids.overlay.listeners.input({ target: qty });
  h.ids.overlay.listeners.input({ target: note });
  await until(() => h.ids.toasts.children.length === 1);
  assert.equal(h.ids.toasts.children[0].textContent, msg);

  // Pressing Save puts the cursor on the wrong box (edit-qty-0), scrolled into view and selected.
  note.value = "back gate";
  events.length = 0;
  h.ids.overlay.listeners.submit({ target: form, preventDefault() {} });
  await until(() => events.length === 3);
  assert.equal(h.ids.toasts.children.at(-1).textContent, msg);
  assert.deepEqual(events, ["scroll:qty", "focus:qty", "select:qty"]);
});
