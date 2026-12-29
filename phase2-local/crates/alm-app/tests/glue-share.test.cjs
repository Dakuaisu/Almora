const assert = require("node:assert/strict");
const { File } = require("node:buffer");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");

const glue = readFileSync(join(__dirname, "../ui/glue.js"), "utf8");
const png = { name: "Bill-42.png", mime: "image/png", bytes: [137, 80, 78, 71, 0, 255] };

function harness({ navigator = {}, android, output = png, denied = false, saved = "/app/outputs/Bill-42.png", reply } = {}) {
  const calls = [];
  const notes = [];
  let click;
  let started;
  let drawn = "";
  const ready = new Promise((resolve) => { started = resolve; });
  // The page drawn: its #printable (with its paper) and its print button's title.
  const view = {
    addEventListener() {},
    querySelector: (selector) => {
      if (selector === "#screen-nav") return { content: {}, dataset: {} };
      if (selector === "#printable") {
        return drawn.includes('id="printable"') ? { dataset: drawn.includes('data-paper="plain"') ? { paper: "plain" } : {} } : null;
      }
      const title = /data-action="print" data-title="([^"]*)"/.exec(drawn);
      return selector === '[data-action="print"][data-title]' && title ? { dataset: { title: title[1] } } : null;
    },
    set innerHTML(html) { drawn = html; started(); },
  };
  const links = [{ media: "all" }, { media: "all" }];
  const elements = {
    app: { addEventListener(type, listener) { if (type === "click") click = listener; } },
    view,
    nav: { replaceChildren() {} },
    toasts: { append(node) { notes.push(node); } },
    "top-actions": { replaceChildren() {} },
    ttl: {},
    tsub: {},
    paper: { media: "not all" },
    "paper-plain": { media: "not all" },
  };
  const document = {
    title: "ALM",
    querySelectorAll: (selector) => selector === 'link[rel="stylesheet"]' ? links : [],
    addEventListener() {},
    getElementById: (id) => elements[id] ?? null,
    createElement: () => ({ setAttribute(name, value) { this[name] = value; }, remove() {} }),
  };
  const invoke = async (command, args) => {
    if (command === "start") return "";
    calls.push({ command, args: args === undefined ? undefined : JSON.parse(JSON.stringify(args)) });
    if (denied) throw new Error("access denied");
    if (reply) return reply(command, args);
    return args.webShare ? output : saved;
  };
  runInNewContext(glue, {
    document, navigator, File, Uint8Array, btoa,
    setTimeout: (fn, delay) => {
      const t = setTimeout(fn, delay);
      t.unref?.();
      return t;
    },
    window: { __TAURI__: { core: { invoke } }, AlmAndroid: android },
  });
  return {
    calls, notes, ready, document, links, sheets: () => [elements.paper.media, elements["paper-plain"].media],
    click: (dataset = { action: "share_file", command: "bill_image_share", id: "42" }) =>
      click({ target: { closest: (selector) => selector.includes("data-fill") ? null : { dataset } } }),
  };
}

test("a supported desktop Web Share hands off the generated file without saving", async () => {
  let shared;
  const h = harness({ navigator: {
    canShare: ({ files }) => files.length === 1 && files[0].type === "image/png",
    share: async (data) => { shared = data; },
  } });
  await h.ready;
  await h.click();
  assert.equal(shared.files[0].name, png.name);
  assert.equal(shared.files[0].type, png.mime);
  assert.deepEqual([...new Uint8Array(await shared.files[0].arrayBuffer())], png.bytes);
  assert.deepEqual(h.calls, [{ command: "bill_image_share", args: { id: "42", q: "", webShare: true } }]);
  assert.deepEqual(h.notes, []);
});

test("a declined Web Share does not save, reveal, or show an error", async () => {
  const h = harness({ navigator: {
    canShare: () => true,
    share: async () => { throw Object.assign(new Error("cancelled"), { name: "AbortError" }); },
  } });
  await h.ready;
  await h.click();
  assert.equal(h.calls.length, 1);
  assert.equal(h.calls[0].args.webShare, true);
  assert.deepEqual(h.notes, []);
});

test("an unsupported file share falls back through the same save and reveal command", async () => {
  const h = harness({ navigator: { canShare: () => false, share: async () => assert.fail("shared") } });
  await h.ready;
  await h.click();
  assert.deepEqual(h.calls.map(({ args }) => args.webShare), [true, false]);
  assert.equal(h.notes[0].textContent, "Saved /app/outputs/Bill-42.png");
});

test("a failed capability probe falls back to save and reveal", async () => {
  const h = harness({ navigator: {
    canShare: () => { throw new TypeError("file sharing unavailable"); },
    share: async () => assert.fail("shared"),
  } });
  await h.ready;
  await h.click();
  assert.deepEqual(h.calls.map(({ args }) => args.webShare), [true, false]);
  assert.equal(h.notes[0].textContent, "Saved /app/outputs/Bill-42.png");
});

test("an unavailable Web Share saves directly through the existing command", async () => {
  const h = harness();
  await h.ready;
  await h.click();
  assert.deepEqual(h.calls, [{ command: "bill_image_share", args: { id: "42", q: "", webShare: false } }]);
  assert.equal(h.notes[0].textContent, "Saved /app/outputs/Bill-42.png");
});

test("a Web Share failure other than a decline falls back to save and reveal", async () => {
  const h = harness({ navigator: {
    canShare: () => true,
    share: async () => { throw Object.assign(new Error("activation expired"), { name: "NotAllowedError" }); },
  } });
  await h.ready;
  await h.click();
  assert.deepEqual(h.calls.map(({ args }) => args.webShare), [true, false]);
  assert.equal(h.notes[0].textContent, "Saved /app/outputs/Bill-42.png");
});

test("Android shares generated bytes rather than accepting a filesystem path", async () => {
  const shared = [];
  const h = harness({ android: { shareFile: (name, bytes) => shared.push({ name, bytes }) } });
  await h.ready;
  await h.click();
  assert.equal(h.calls[0].args.webShare, true);
  assert.equal(shared[0].name, png.name);
  assert.deepEqual([...Buffer.from(shared[0].bytes, "base64")], png.bytes);
});

test("a denied owner command never reaches a platform share or fallback", async () => {
  let shared = false;
  const h = harness({ denied: true, navigator: {
    canShare: () => true,
    share: async () => { shared = true; },
  } });
  await h.ready;
  await h.click();
  assert.equal(shared, false);
  assert.equal(h.calls.length, 1);
  assert.equal(h.notes[0].role, "alert");
});

test("a denied owner command cannot reach the Android bridge", async () => {
  let shared = false;
  const h = harness({ denied: true, android: { shareFile: () => { shared = true; } } });
  await h.ready;
  await h.click();
  assert.equal(shared, false);
  assert.equal(h.calls.length, 1);
  assert.equal(h.notes[0].role, "alert");
});

test("an export uses the same file handoff with its original command and MIME", async () => {
  let shared;
  const output = { name: "ALM-sales.csv", mime: "text/csv", bytes: [97, 44, 98, 10] };
  const h = harness({ output, navigator: {
    canShare: () => true,
    share: async (data) => { shared = data; },
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "export_file", q: "csv" });
  assert.deepEqual(h.calls[0], { command: "export_file", args: { id: "0", q: "csv", webShare: true } });
  assert.equal(shared.files[0].name, output.name);
  assert.equal(shared.files[0].type, output.mime);
  assert.deepEqual([...new Uint8Array(await shared.files[0].arrayBuffer())], output.bytes);
});

test("a saved file says what Rust named it, and its path where Rust named nothing", async () => {
  const h = harness({ saved: "/app/outputs/ALM_export_2025-04-30.xls" });
  await h.ready;
  await h.click({ action: "share_file", command: "export_file", q: "xls", saved: "Excel exported ✓" });
  assert.equal(h.notes[0].textContent, "Excel exported ✓");
  await h.click({ action: "share_file", command: "export_file", q: "xls" });
  assert.equal(h.notes[1].textContent, "Saved /app/outputs/ALM_export_2025-04-30.xls");
});

test("a backup copy opens the native save dialog even where desktop Web Share is available", async () => {
  const output = { name: "backup.json", mime: "application/json", bytes: [123, 125] };
  const h = harness({ output, saved: "/Users/owner/Documents/backup.json", navigator: {
    canShare: () => true,
    share: async () => assert.fail("a copy to keep must not go to the share sheet"),
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "backup_share", q: output.name, save: "1" });
  assert.deepEqual(h.calls, [{ command: "backup_share", args: { id: "0", q: output.name, webShare: false } }]);
  assert.equal(h.notes[0].textContent, "Saved /Users/owner/Documents/backup.json");
});

test("Android receives the backup JSON bytes through the file bridge", async () => {
  let shared;
  const output = { name: "backup.json", mime: "application/json", bytes: [123, 125] };
  const h = harness({ output, android: {
    shareFile: (name, bytes) => { shared = { name, bytes }; return true; },
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "backup_share", q: output.name, save: "1" });
  assert.equal(shared.name, output.name);
  assert.deepEqual([...Buffer.from(shared.bytes, "base64")], output.bytes);
  assert.deepEqual(h.calls.map(({ args }) => args.webShare), [true]);
});

test("cancelling a backup save shows no saved notification", async () => {
  const h = harness({ saved: null, navigator: {
    canShare: () => true,
    share: async () => assert.fail("shared"),
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "backup_share", q: "backup.json", save: "1" });
  assert.deepEqual(h.calls.map(({ args }) => args.webShare), [false]);
  assert.deepEqual(h.notes, []);
});

test("cancelling the save fallback after an unsupported backup share is silent", async () => {
  const output = { name: "backup.json", mime: "application/json", bytes: [123, 125] };
  const h = harness({ output, saved: null, navigator: {
    canShare: () => false,
    share: async () => assert.fail("shared"),
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "backup_share", q: output.name });
  assert.deepEqual(h.calls.map(({ args }) => args.webShare), [true, false]);
  assert.deepEqual(h.notes, []);
});

test("a WhatsApp button asks Rust for its row's wa.me link and opens only that", async () => {
  const link = "https://wa.me/919876543210";
  const h = harness({ reply: (command) => (command === "supplier_whatsapp_url" ? link : null) });
  await h.ready;
  await h.click({ action: "open_url", command: "supplier_whatsapp_url", id: "3" });
  assert.deepEqual(h.calls, [
    { command: "supplier_whatsapp_url", args: { id: "3" } },
    { command: "link_paste", args: { url: link } },
    { command: "open_url", args: { url: link } },
  ]);
});

test("a WhatsApp button without a row sends no ID, and Android opens the link itself", async () => {
  const link = "https://wa.me/?text=*Rate%20List*";
  const opened = [];
  const h = harness({ saved: link, android: { openUrl: (url) => opened.push(url) } });
  await h.ready;
  await h.click({ action: "open_url", command: "rate_whatsapp_url" });
  assert.deepEqual(h.calls, [{ command: "rate_whatsapp_url", args: {} }]);
  assert.deepEqual(opened, [link]);
});

test("a refused WhatsApp link opens nothing and says why", async () => {
  const opened = [];
  const h = harness({ denied: true, android: { openUrl: (url) => opened.push(url) } });
  await h.ready;
  await h.click({ action: "open_url", command: "customer_reminder_url", id: "c1" });
  assert.deepEqual(opened, []);
  assert.equal(h.calls.length, 1);
  assert.equal(h.notes[0].role, "alert");
});

test("a bill's WhatsApp shares the picture where files can be shared", async () => {
  let shared;
  const h = harness({ navigator: {
    canShare: () => true,
    share: async (data) => { shared = data; },
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "bill_image_share", id: "42", chat: "bill_chat_url", fallback: "bill_whatsapp_url" });
  assert.equal(shared.files[0].name, png.name);
  assert.deepEqual(h.calls.map((c) => c.command), ["bill_image_share"]);
});

test("where it can only save the picture, the customer's chat opens to attach it in", async () => {
  const chat = "https://wa.me/919876543210";
  const h = harness({ reply: (command) => {
    if (command === "bill_chat_url") return chat;
    return command === "open_url" || command === "link_paste" ? null : "/app/outputs/Bill-42.png";
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "bill_image_share", id: "42", chat: "bill_chat_url", fallback: "bill_whatsapp_url" });
  assert.deepEqual(h.calls.map((c) => c.command), ["bill_image_share", "bill_chat_url", "link_paste", "open_url"]);
  assert.deepEqual(h.calls[3].args, { url: chat });
  assert.equal(h.notes[0].textContent, "Bill image saved — attach it in the WhatsApp chat that opened");
});

test("with no valid mobile the saved picture opens no chat", async () => {
  const h = harness({ reply: (command) => (command === "bill_chat_url" ? "" : "/app/outputs/Bill-42.png") });
  await h.ready;
  await h.click({ action: "share_file", command: "bill_image_share", id: "42", chat: "bill_chat_url" });
  assert.deepEqual(h.calls.map((c) => c.command), ["bill_image_share", "bill_chat_url"]);
  assert.equal(h.notes[0].textContent, "Bill image saved");
});

test("a purchase order's picture is saved with the supplier's chat opened, in the order's words", async () => {
  const order = { action: "share_file", command: "po_image_share", id: "3", chat: "po_chat_url", fallback: "po_whatsapp_url", saved: "Order image saved" };
  for (const [chat, note] of [
    ["https://wa.me/919876543210", "Order image saved — attach it in the WhatsApp chat that opened"],
    ["", "Order image saved"],
  ]) {
    const h = harness({ reply: (command) => {
      if (command === "po_chat_url") return chat;
      return command === "open_url" || command === "link_paste" ? null : "/app/outputs/Order-PO-003.png";
    } });
    await h.ready;
    await h.click(order);
    assert.deepEqual(h.calls.map((c) => c.command), ["po_image_share", "po_chat_url", ...(chat ? ["link_paste", "open_url"] : [])]);
    assert.deepEqual(h.calls[0].args, { id: "3", q: "", webShare: false });
    assert.equal(h.notes[0].textContent, note);
  }
});

test("when no picture can be made the bill goes as text", async () => {
  const text = "https://wa.me/?text=*Shop*";
  const h = harness({ reply: (command) => {
    if (command === "bill_image_share") throw new Error("image failed");
    return command === "bill_whatsapp_url" ? text : null;
  } });
  await h.ready;
  await h.click({ action: "share_file", command: "bill_image_share", id: "42", chat: "bill_chat_url", fallback: "bill_whatsapp_url" });
  assert.deepEqual(h.calls.map((c) => c.command), ["bill_image_share", "bill_whatsapp_url", "link_paste", "open_url"]);
  assert.deepEqual(h.calls[3].args, { url: text });
});

test("a link too long for Windows: the message is copied first, then its chat opens", async () => {
  const order = [];
  const paste = { chat: "https://wa.me/", text: "*Rate List*\nLime — ₹120.5" };
  const h = harness({
    navigator: { clipboard: { writeText: async (text) => order.push(["copy", text]) } },
    reply: (command, args) => {
      order.push([command, args.url]);
      if (command === "link_paste") return paste;
      return command === "open_url" ? null : "https://wa.me/?text=long";
    },
  });
  await h.ready;
  await h.click({ action: "open_url", command: "rate_whatsapp_url" });
  // Chromium refuses a clipboard write once the opened browser has taken the focus.
  assert.deepEqual(order, [
    ["rate_whatsapp_url", undefined],
    ["link_paste", "https://wa.me/?text=long"],
    ["copy", paste.text],
    ["open_url", paste.chat],
  ]);
  assert.equal(h.notes[0].textContent, "The message is copied: paste it in the WhatsApp chat that opened.");
});

test("when the message cannot be copied no chat opens and it says so", async () => {
  const h = harness({
    navigator: { clipboard: { writeText: async () => { throw new Error("Document is not focused."); } } },
    reply: (command) => (command === "link_paste" ? { chat: "https://wa.me/", text: "long" } : "https://wa.me/?text=long"),
  });
  await h.ready;
  await h.click({ action: "open_url", command: "rate_whatsapp_url" });
  assert.deepEqual(h.calls.map((c) => c.command), ["rate_whatsapp_url", "link_paste"]);
  assert.equal(h.notes.length, 1);
  assert.equal(h.notes[0].role, "alert");
  assert.equal(
    h.notes[0].textContent,
    "This message is too long to open in WhatsApp here, and it could not be copied: Error: Document is not focused.",
  );
});

test("a bill's Web Share carries the HTML's title and text beside the picture", async () => {
  let shared;
  const words = { title: "Estimate #42", text: "ALM Enterprises (synthetic) — Estimate #42" };
  const h = harness({
    navigator: { canShare: () => true, share: async (data) => { shared = data; } },
    output: { ...png, ...words },
  });
  await h.ready;
  await h.click();
  assert.equal(shared.files.length, 1);
  assert.deepEqual({ title: shared.title, text: shared.text }, words);
  // A file without words (an export) is shared alone.
  let alone;
  const plain = harness({ navigator: { canShare: () => true, share: async (data) => { alone = data; } } });
  await plain.ready;
  await plain.click();
  assert.deepEqual(Object.keys(alone), ["files"]);
});

test("a page with a print title names the document and prints on paper until the next page is drawn", async () => {
  const pages = {
    estimate: '<div class="row no-print"><button class="btn" data-action="print" data-title="Estimate-7-Synthetic Customer">🖨️ Print</button></div><div id="printable"><div class="invoice"></div></div>',
    rateprint: '<button class="btn" data-action="print" data-title="Rate List">🖨️ Print</button><div id="printable" data-paper="plain"></div>',
    sales: "<p>Sales</p>",
  };
  const h = harness({ reply: (command, args) => command === "screen" ? pages[args.tab] : null });
  await h.ready;
  const state = () => [h.document.title, h.links.map((link) => link.media).join(), ...h.sheets()];
  assert.deepEqual(state(), ["ALM", "all,all", "not all", "not all"]);
  await h.click({ action: "screen", tab: "estimate" });
  assert.deepEqual(state(), ["Estimate-7-Synthetic Customer", "screen,screen", "print", "not all"]);
  // Printing leaves the title to the page: print_page only asks for the dialog.
  await h.click({ action: "print", title: "Estimate-7-Synthetic Customer" });
  assert.deepEqual(state(), ["Estimate-7-Synthetic Customer", "screen,screen", "print", "not all"]);
  await h.click({ action: "screen", tab: "rateprint" });
  assert.deepEqual(state(), ["Rate List", "screen,screen", "not all", "print"]);
  await h.click({ action: "screen", tab: "sales" });
  assert.deepEqual(state(), ["ALM", "all,all", "not all", "not all"]);
  assert.deepEqual(h.calls.map((call) => call.command), ["screen", "print_page", "screen", "screen"]);
});

for (const android of [false, true]) {
  test(`one press draws the page to print and opens the ${android ? "Android" : "desktop"} dialog on it`, async () => {
    const printed = [];
    let ticked = true;
    const h = harness({
      android: android ? { print: (title) => printed.push([title, ...h.sheets()]) } : undefined,
      reply: (command, args) => {
        if (command === "print_page") return void printed.push([h.document.title, ...h.sheets()]);
        if (command !== "screen") return null;
        if (!ticked) throw "Tick at least one item first";
        return `<button data-action="print" data-title="Rate List">Print</button><div id="printable" data-paper="plain">${args.tab}</div>`;
      },
    });
    await h.ready;
    const save = { action: "print", tab: "rateprint", title: "Rate List", said: "In the dialog, choose 'Save as PDF'" };
    await h.click(save);
    // The paper's rules are on before the dialog reads the page.
    assert.deepEqual(printed, [["Rate List", "not all", "print"]]);
    assert.deepEqual(h.calls[0], { command: "screen", args: { tab: "rateprint" } });
    assert.equal(h.notes.at(-1).textContent, "In the dialog, choose 'Save as PDF'");
    ticked = false;
    await h.click(save);
    assert.equal(printed.length, 1, "nothing is printed without a page");
    assert.equal(h.notes.at(-1).textContent, "Tick at least one item first");
  });
}
