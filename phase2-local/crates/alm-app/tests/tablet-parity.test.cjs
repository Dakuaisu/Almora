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
const ui = join(__dirname, "../ui");
const fixture = `
  <template id="screen-nav" data-title="Synthetic screen" data-subtitle="Tablet test">
    <button id="nav-control" class="navitem" type="button">Navigate</button>
  </template>
  <template id="screen-actions"><button class="btn" type="button">Synthetic action</button></template>
  <div class="row">
    <button id="small-button" class="btn sm" type="button">Edit</button>
    <button id="close-button" class="x" type="button">×</button>
    <button id="link-button" class="list-link" type="button">Open</button>
    <details><summary id="summary" class="btn sm">More</summary>Details</details>
    <input id="text-input" class="inp" aria-label="Synthetic text">
    <select id="select" class="inp" aria-label="Synthetic choice"><option>One</option></select>
    <textarea id="textarea" class="inp" aria-label="Synthetic notes"></textarea>
    <label><input id="checkbox" type="checkbox"> Check</label>
    <label><input id="radio" type="radio" name="synthetic"> Radio</label>
  </div>
  <div class="autobox" style="width:200px"><div class="autolist show" role="listbox">
    <div role="option" aria-selected="false"><button id="option" type="button" tabindex="-1" data-fill="synthetic=1">Synthetic option</button></div>
  </div></div>
  <div class="tbl-wrap" id="wrapped"><table><tbody><tr>
    <td style="min-width:1400px">Synthetic wide table</td>
  </tr></tbody></table></div>
  <table id="bare"><tbody><tr><td style="min-width:1400px">Synthetic wide table</td></tr></tbody></table>
`;

const measureControls = `
          (function waitFocus(tries) {
            if (!document.getElementById("nav-control")) return setTimeout(() => waitFocus(tries), 20);
            window.focus();
            if (!document.hasFocus() && tries < 40) return setTimeout(() => waitFocus(tries + 1), 20);
            const ids = ["nav-control", "small-button", "close-button", "link-button", "summary",
              "text-input", "select", "textarea", "checkbox", "radio", "option"];
            const controls = Object.fromEntries(ids.map((id) => {
              const element = document.getElementById(id);
              const box = element.getBoundingClientRect();
              element.focus();
              const style = getComputedStyle(element);
              return [id, {width: box.width, height: box.height,
                focus: document.activeElement === element && style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 2}];
            }));
            const scroll = Object.fromEntries(["wrapped", "bare"].map((id) => {
              const element = document.getElementById(id);
              element.scrollLeft = 200;
              return [id, {client: element.clientWidth, content: element.scrollWidth, left: element.scrollLeft}];
            }));
            const view = document.getElementById("view");
            document.getElementById("results").textContent = btoa(JSON.stringify({
              viewport: [innerWidth, innerHeight], controls, scroll,
              view: {client: view.clientWidth, content: view.scrollWidth}
            }));
          })(0);
`;

function inspect(width, height, body = fixture, measure = measureControls) {
  const dir = mkdtempSync(join(tmpdir(), "alm-tablet-test-"));
  try {
    const styles = ["alm.css", "app.css"].map((name) => readFileSync(join(ui, name), "utf8")).join("\n");
    const glue = readFileSync(join(ui, "glue.js"), "utf8");
    const shell = readFileSync(join(ui, "index.html"), "utf8")
      .replace(/<link rel="stylesheet" href="(?:alm|app)\.css">/g, "")
      .replace("</head>", `<style>${styles}</style></head>`)
      .replace('<script src="glue.js"></script>', `
        <script>window.__TAURI__ = {core: {invoke: async () => ${JSON.stringify(body)}}};</script>
        <script>${glue}</script>
        <pre id="results"></pre>
        <script>${measure}</script>`);
    const file = join(dir, "fixture.html");
    writeFileSync(file, shell);
    const result = spawnSync(browser, [
      "--headless=new", "--disable-gpu", "--disable-background-networking", "--disable-sync",
      "--no-first-run", "--no-default-browser-check", "--disable-component-update",
      "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost", "--touch-events=enabled",
      `--user-data-dir=${join(dir, "profile")}`, `--window-size=${width},${height}`,
      "--virtual-time-budget=1000", "--dump-dom", pathToFileURL(file).href,
    ], { encoding: "utf8", timeout: 30000, maxBuffer: 4 * 1024 * 1024 });
    assert.equal(result.status, 0, result.stderr || String(result.error));
    const encoded = result.stdout.match(/<pre id="results">([^<]+)<\/pre>/);
    assert.ok(encoded, "browser did not return the fixture measurements");
    return JSON.parse(Buffer.from(encoded[1], "base64").toString("utf8"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

for (const [orientation, width, height] of [["portrait", 800, 1280], ["landscape", 1280, 800]]) {
  test(`tablet ${orientation}: touch targets, focus rings, and table scrolling`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const result = inspect(width, height);
    if (process.env.ALM_TABLET_MEASURE) console.log(`${orientation}: ${JSON.stringify(result)}`);
    assert.equal(result.viewport[0], width);
    assert.equal(result.viewport[1] > result.viewport[0], orientation === "portrait");
    for (const [id, control] of Object.entries(result.controls)) {
      assert.ok(control.width >= 48 && control.height >= 48, `${id}: ${control.width}x${control.height}`);
      assert.equal(control.focus, true, `${id}: keyboard focus is not visible`);
    }
    for (const [id, table] of Object.entries(result.scroll)) {
      assert.ok(table.content > table.client && table.left > 0, `${id}: table cannot scroll horizontally`);
    }
    assert.ok(result.view.content <= result.view.client, "wide tables must not widen the main view");
  });
}

// New Bill's markup (views/bill.rs): a Piece line with a typed rate, then the item picker.
const billFixture = `
  <template id="screen-nav" data-title="New Bill" data-subtitle="Tablet test"></template>
  <div class="bill-form" style="max-width:1050px;margin:0 auto"><div class="grid" style="grid-template-columns:1fr"><div id="bill-body">
    <div class="card"><div class="bill-items" style="margin-top:12px">
      <div id="bill-labels" class="bill-line bill-labels"><div>Item</div><div class="num">MRP</div><div class="num">Pcs/Pkt</div><div>Unit</div><div class="num">Rate ₹</div><div class="num">Qty</div><div class="num">Amount</div><div></div></div>
      <form id="piece-line" class="bill-line"><input type="hidden" name="line" value="1"><b>Synthetic Six Pack</b><input class="inp num" value="12.5" readonly tabindex="-1" aria-label="MRP for item 1" style="color:var(--mut2)"><span class="num muted" style="font-size:12px">6</span><select class="inp" name="unit" aria-label="Unit for item 1" style="padding:9px 4px"><option value="Packet">Packet</option><option value="Piece" selected>Piece</option></select><input class="inp num" name="rate" inputmode="decimal" value="12345.00" aria-label="Rate for item 1"><input class="inp num" name="qty" inputmode="numeric" value="1" aria-label="Quantity for item 1" required><span class="num"><b>₹12,345.00</b></span><span class="row" style="gap:4px"><button class="btn sm" type="submit">Set</button><button class="x" type="button" aria-label="Remove item 1">×</button></span></form>
      <form id="bill-item-1" class="bill-line"><input type="hidden" name="row" value="1"><div class="autobox"><input class="inp" placeholder="Type item…" aria-label="Item"><input type="hidden" name="product" value=""><button class="btn sm" type="button">Browse</button></div><span class="num muted">—</span><span class="num muted">—</span><span class="muted">Packet</span><span class="num muted">—</span><input class="inp num" value="" placeholder="crates" aria-label="New item quantity"><span class="num muted">—</span><span class="row" style="gap:4px"><button type="submit" hidden aria-hidden="true" tabindex="-1"></button><button class="x" type="button" aria-label="Remove blank row">×</button></span></form>
    </div><div class="row" style="margin-top:8px"><button type="button" class="btn sm">＋ Add Item</button> <button type="button" class="btn sm">📦 Add Crate</button></div></div>
    <div class="card"><div class="row" style="justify-content:flex-end"><button id="save-bill" class="btn primary" type="button">Save Bill as Draft</button></div></div>
  </div></div></div>
`;

const measureBill = `
  setTimeout(() => {
    const box = (element) => {
      const r = element.getBoundingClientRect();
      return {left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height};
    };
    const line = document.getElementById("piece-line");
    const shown = (row) => [...row.children].filter((cell) => getComputedStyle(cell).display !== "none")
      .map((cell) => ({tag: cell.tagName, box: box(cell), client: cell.clientWidth, content: cell.scrollWidth}));
    const select = line.querySelector("select");
    const probe = document.createElement("span");
    probe.style.font = getComputedStyle(select).font;
    probe.textContent = "Packet";
    document.body.append(probe);
    const view = document.getElementById("view");
    document.getElementById("results").textContent = btoa(JSON.stringify({
      viewport: [innerWidth, innerHeight],
      view: {client: view.clientWidth, content: view.scrollWidth, box: box(view)},
      card: box(line.closest(".card")),
      rows: [shown(document.getElementById("bill-labels")), shown(line), shown(document.getElementById("bill-item-1"))],
      controls: [...line.querySelectorAll("input:not([type=hidden]), select, button")].map(box),
      actions: [...line.querySelectorAll("button")].map(box),
      line: box(line),
      select: {client: select.clientWidth, text: probe.getBoundingClientRect().width},
      save: box(document.getElementById("save-bill")),
    }));
  }, 100);
`;

for (const [orientation, width, height] of [["portrait", 800, 1280], ["landscape", 1280, 800]]) {
  test(`tablet ${orientation}: New Bill lines fit the screen`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const result = inspect(width, height, billFixture, measureBill);
    if (process.env.ALM_TABLET_MEASURE) console.log(`${orientation}: ${JSON.stringify(result)}`);
    assert.equal(result.viewport[0], width);
    assert.ok(result.view.content <= result.view.client, `the bill widens the view: ${result.view.content} > ${result.view.client}`);
    assert.ok(result.save.right <= result.view.box.right, "Save Bill as Draft is cut off");
    result.rows.forEach((cells, row) => cells.forEach((cell, index) => {
      assert.ok(cell.box.left >= result.card.left && cell.box.right <= result.card.right, `row ${row} cell ${index} leaves its card`);
      assert.ok(cell.content <= cell.client, `row ${row} cell ${index} (${cell.tag}) clips its text`);
      cells.slice(index + 1).forEach((other, offset) => {
        const apart = cell.box.right <= other.box.left || other.box.right <= cell.box.left
          || cell.box.bottom <= other.box.top || other.box.bottom <= cell.box.top;
        assert.ok(apart, `row ${row}: cells ${index} and ${index + offset + 1} overlap`);
      });
    }));
    for (const control of result.controls) {
      assert.ok(control.width >= 48 && control.height >= 48, `${control.width}x${control.height}`);
    }
    const [set, remove] = result.actions;
    assert.ok(set.top < remove.bottom && remove.top < set.bottom && set.right <= remove.left, "Set and × are not side by side");
    const rows = orientation === "portrait" ? 2 : 1;
    assert.ok(result.line.height <= rows * 60, `one bill line is ${result.line.height}px tall`);
    assert.ok(result.select.client >= result.select.text + 16, `"Packet" does not fit its select: ${JSON.stringify(result.select)}`);
  });
}

// A bill's payment form as Owner review renders it (views/payment.rs, views/drafts.rs): date,
// Payment Mode, Paid Now, Paid Full / Full + Old / On Credit, and the totals.
const paymentFixture = `
  <template id="screen-nav" data-title="Owner review" data-subtitle="Tablet test"></template>
  <div class="card"><h3>Owner posting</h3>
  <form id="pay-form" class="pay-form" data-action="sale_prepare" data-payload="terms" data-live="pay_live" data-target="pay-totals"><div class="row pay-block"><div id="pay-grid" class="pay-grid"><div><label for="pay-date">Bill date</label><input id="pay-date" class="inp" type="date" name="date" value="2025-04-30" required></div><div><label for="pay-mode">Payment Mode</label><select id="pay-mode" class="inp" name="mode"><option value="Cash" selected>Cash</option><option value="Online">Online</option><option value="Credit">Credit</option></select></div><div><label for="pay-paid">Paid Now ₹</label><input id="pay-paid" class="inp num" name="paid" inputmode="decimal" value="12,34,567.50" placeholder="0" required></div><div id="pay-quick" class="row pay-quick"><button class="pill" type="button" data-set="paid=241.00">Paid Full</button><button class="pill" type="button" data-set="paid=341.50">Full + Old</button><button class="pill" type="button" data-set="paid=0">On Credit</button></div></div><div id="pay-totals" class="bill-totals" aria-live="polite"><div class="row" style="justify-content:space-between;padding:5px 0;gap:12px;flex-wrap:nowrap"><span class="muted">Bill Amount</span><b>₹12,34,567</b></div><div class="row" style="justify-content:space-between;padding:5px 0;gap:12px;flex-wrap:nowrap"><span class="muted">Old Balance</span><b class="neg">₹-1,00,000</b></div><div class="row" style="justify-content:space-between;padding:5px 0;gap:12px;flex-wrap:nowrap"><span class="muted">Paid</span><b class="pos">₹12,34,568</b></div><hr class="sep" style="margin:7px 0"><div class="row" style="justify-content:space-between;padding:8px 11px;background:var(--bg2);border-radius:9px;margin-top:4px;flex-wrap:nowrap"><b>New Balance</b><b class="pos" style="font-size:18px">₹-1,00,001</b></div></div></div><div class="row" style="justify-content:flex-end;margin-top:10px"><button id="pay-review" class="btn" type="submit">Review sale terms</button></div></form></div>
`;

const measurePayment = `
  setTimeout(() => {
    const box = (element) => {
      const r = element.getBoundingClientRect();
      return {left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height};
    };
    const view = document.getElementById("view");
    const groups = ["pay-grid", "pay-quick", "pay-totals"].map((id) =>
      [...document.getElementById(id).children].map((cell) => ({tag: cell.tagName, box: box(cell),
        client: cell.clientWidth, content: cell.scrollWidth})));
    document.getElementById("results").textContent = btoa(unescape(encodeURIComponent(JSON.stringify({
      viewport: [innerWidth, innerHeight],
      view: {client: view.clientWidth, content: view.scrollWidth, box: box(view)},
      card: box(document.getElementById("pay-form").closest(".card")),
      grid: box(document.getElementById("pay-grid")),
      totals: box(document.getElementById("pay-totals")),
      groups,
      controls: [...document.querySelectorAll("#pay-form input, #pay-form select, #pay-form button")].map(box),
      review: box(document.getElementById("pay-review")),
    }))));
  }, 100);
`;

for (const [orientation, width, height] of [["portrait", 800, 1224], ["landscape", 1280, 744]]) {
  test(`tablet ${orientation}: a bill's payment form fits without cuts or overlaps`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const result = inspect(width, height, paymentFixture, measurePayment);
    if (process.env.ALM_TABLET_MEASURE) console.log(`${orientation}: ${JSON.stringify(result)}`);
    assert.equal(result.viewport[0], width);
    assert.ok(result.view.content <= result.view.client, `the form widens the view: ${result.view.content} > ${result.view.client}`);
    assert.ok(result.review.right <= result.card.right && result.review.left >= result.card.left, "Review sale terms is cut off");
    result.groups.forEach((cells, group) => cells.forEach((cell, index) => {
      assert.ok(cell.box.left >= result.card.left - 0.5 && cell.box.right <= result.card.right + 0.5, `group ${group} cell ${index} leaves its card`);
      assert.ok(cell.content <= cell.client + 1, `group ${group} cell ${index} (${cell.tag}) clips its text`);
      cells.slice(index + 1).forEach((other, offset) => {
        const apart = cell.box.right <= other.box.left + 0.5 || other.box.right <= cell.box.left + 0.5
          || cell.box.bottom <= other.box.top + 0.5 || other.box.bottom <= cell.box.top + 0.5;
        assert.ok(apart, `group ${group}: cells ${index} and ${index + offset + 1} overlap`);
      });
    }));
    const apart = result.grid.right <= result.totals.left || result.totals.bottom <= result.grid.top
      || result.grid.bottom <= result.totals.top;
    assert.ok(apart, "the fields and the totals overlap");
    for (const control of result.controls) {
      assert.ok(control.width >= 48 && control.height >= 48, `${control.width}x${control.height}`);
    }
  });
}

// J2 (3): the Rate List's actions as Rust renders them (views/nav.rs): no button is narrower than
// its text; the bar scrolls when they do not all fit.
const actionsFixture = `
  <template id="screen-nav" data-title="Rate List" data-subtitle="Tick the brands and items you want, then print or send"></template>
  <template id="screen-actions"><button type="button" class="btn" data-copy="rate_copy_text">📋 Copy</button><button type="button" class="btn" data-action="print" data-tab="rateprint" data-title="Rate List">🖨️ Print</button><button type="button" class="btn" data-action="print" data-tab="rateprint" data-title="Rate List" data-said="In the dialog, choose 'Save as PDF'">📄 Save PDF</button><button type="button" class="btn wa" data-action="open_url" data-command="rate_whatsapp_url">💬 WhatsApp</button></template>
`;
const measureActions = `
  setTimeout(() => {
    const buttons = [...document.querySelectorAll("#top-actions .btn")]
      .map((b) => ({text: b.textContent, client: b.clientWidth, content: b.scrollWidth, height: b.offsetHeight}));
    document.getElementById("results").textContent = btoa(unescape(encodeURIComponent(JSON.stringify({buttons}))));
  }, 100);
`;

for (const [orientation, width, height] of [["portrait", 800, 1224], ["landscape", 1280, 744]]) {
  test(`tablet ${orientation}: the top actions keep their text inside them`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const { buttons } = inspect(width, height, actionsFixture, measureActions);
    assert.equal(buttons.length, 4);
    for (const button of buttons) {
      assert.ok(button.content <= button.client, `${button.text}: ${button.content} > ${button.client}`);
      assert.ok(button.height >= 48, `${button.text}: ${button.height}px high`);
    }
  });
}

// A GST invoice line as rendered by src/views/gst_sales/form.rs: at 800 px and 1280 px no box is
// covered by another, every control is at least 48 px, and its text is readable.
const gstLineFixture = `
  <template id="screen-nav" data-title="GST Invoice" data-subtitle="Tablet test"></template>
  <div style="max-width:1050px;margin:0 auto"><div class="card"><div class="bill-items" style="margin-top:12px">
    <div class="gst-line bill-labels"><div>Item</div><div>HSN</div><div>Unit</div><div class="num">Qty</div><div class="num">Rate ₹</div><div class="num">GST %</div><div class="num">Pack</div><div class="num">Amount</div><div></div></div>
    <div id="gst-row" class="gst-line"><div class="autobox"><input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="gst-item-list-0" id="gst-item-0" name="item_0" data-search="gst_item_search" autocomplete="off" placeholder="Type item…" aria-label="Item 1" value="Synthetic Lime"><button class="btn sm" type="button" data-search-open aria-label="Browse Item 1 suggestions" aria-controls="gst-item-list-0" aria-expanded="false" aria-haspopup="listbox">Browse</button><div class="autolist" id="gst-item-list-0" role="listbox" aria-label="Item 1 suggestions"></div></div><input class="inp" id="gst-hsn-0" name="hsn_0" type="text" inputmode="numeric" aria-label="HSN 1" value="22029090"><div><label> <select class="inp" id="gst-unit-0" name="unit_0"><option value="Case" selected>Case</option><option value="Piece">Piece</option></select></label></div><input class="inp num" id="gst-qty-0" name="qty_0" inputmode="numeric" aria-label="Quantity 1" value="3"><input class="inp num" id="gst-rate-0" name="rate_0" inputmode="decimal" aria-label="Rate 1" value="33.35"><input class="inp num" id="gst-gst-0" name="gst_0" placeholder="auto" aria-label="GST % 1" value="40"><input class="inp num" id="gst-pack-0" name="pack_0" inputmode="numeric" aria-label="Pack 1" value="24"><span class="num" style="font-weight:700;padding:9px 4px" id="gst-amount-0">₹100.05</span><button class="x" style="font-size:17px" type="submit" name="intent" value="remove:0" aria-label="Remove line 1">×</button></div>
  </div></div></div>
`;

const measureGstLine = `
  setTimeout(() => {
    const row = document.getElementById("gst-row");
    const controls = [...row.querySelectorAll("input:not([type=hidden]), select, button")].map((e) => {
      e.scrollIntoView({ block: "center", inline: "center" });
      const b = e.getBoundingClientRect();
      const t = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
      const s = getComputedStyle(e);
      const inner = b.width - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight) - 2;
      return {
        id: e.id || e.getAttribute("aria-label") || e.textContent.trim(),
        tag: e.tagName,
        width: b.width,
        height: b.height,
        inner,
        covered: !(t === e || e.contains(t) || (t && t.tagName === "LABEL" && t.contains(e))),
        top: t ? (t.tagName + "#" + (t.id || "") + "." + t.className) : "none",
        box: { left: b.left, right: b.right, top: b.top, bottom: b.bottom },
      };
    });
    document.getElementById("results").textContent = btoa(unescape(encodeURIComponent(JSON.stringify({ controls }))));
  }, 100);
`;

for (const [orientation, width, height] of [["portrait", 800, 1224], ["landscape", 1280, 744]]) {
  test(`tablet ${orientation}: GST invoice line has no covered boxes and every control is >= 48 px and readable`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const { controls } = inspect(width, height, gstLineFixture, measureGstLine);
    assert.ok(controls.length >= 8);
    controls.forEach((c, i) => {
      assert.equal(c.covered, false, `${c.id} covered by ${c.top}`);
      assert.ok(c.width >= 48 && c.height >= 48, `${c.id}: ${c.width}x${c.height}`);
      if (c.tag === "INPUT" || c.tag === "SELECT") {
        assert.ok(c.inner >= 26, `${c.id} inner width ${c.inner}px is too narrow to read`);
      }
      controls.slice(i + 1).forEach((o) => {
        const apart = c.box.right <= o.box.left + 0.5 || o.box.right <= c.box.left + 0.5
          || c.box.bottom <= o.box.top + 0.5 || o.box.bottom <= c.box.top + 0.5;
        assert.ok(apart, `${c.id} and ${o.id} overlap`);
      });
    });
  });
}

// A name that opens something: the HTML's `<a class="list-link">` is a button here. Beside it is
// the same class on a link, as the HTML draws it.
const linkFixture = (theme) => `
  <template id="screen-nav" data-title="Customers" data-subtitle="Tablet test"></template>
  <template id="screen-theme" data-theme="${theme}" data-privacy="off"></template>
  <div class="card"><table><tbody><tr>
    <td id="as-button"><button type="button" class="list-link" data-action="customer_open" data-id="c1">Synthetic Customer</button></td>
    <td id="as-link"><a class="list-link">Synthetic Customer</a></td>
  </tr></tbody></table></div>
`;
const measureLink = `
  setTimeout(() => {
    const look = (id) => {
      const element = document.querySelector(id + " .list-link");
      const style = getComputedStyle(element);
      const box = element.getBoundingClientRect();
      return {color: style.color, back: style.backgroundColor, image: style.backgroundImage, border: style.borderTopWidth,
        weight: style.fontWeight, size: style.fontSize, family: style.fontFamily, shadow: style.boxShadow,
        width: box.width, height: box.height};
    };
    document.getElementById("results").textContent = btoa(unescape(encodeURIComponent(JSON.stringify({
      button: look("#as-button"), link: look("#as-link"),
      card: getComputedStyle(document.querySelector(".card")).backgroundColor,
    }))));
  }, 100);
`;
const luminance = (color) => {
  const [r, g, b] = color.match(/[\d.]+/g).slice(0, 3).map((part) => {
    const c = Number(part) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (one, other) => {
  const [low, high] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
};

for (const theme of ["light", "dark"]) {
  test(`a name that opens something looks like the HTML's link (${theme}) and keeps its size for a finger`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const { button, link, card } = inspect(1280, 800, linkFixture(theme), measureLink);
    assert.equal(button.border, "0px");
    assert.equal(button.back, "rgba(0, 0, 0, 0)");
    assert.equal(button.image, "none");
    assert.equal(button.shadow, "none");
    for (const part of ["color", "weight", "size", "family"]) assert.equal(button[part], link[part], part);
    assert.ok(contrast(button.color, card) >= 4.5, `${button.color} on ${card}`);
    assert.ok(button.width >= 48 && button.height >= 48, `${button.width}x${button.height}`);
  });
}

// "Match device" on Settings (views/settings.rs): the page holds both sentences and shows the one
// that is true of the device.
const deviceFixture = `
  <template id="screen-nav" data-title="Settings" data-subtitle="Tablet test"></template>
  <div class="help"><span class="when-light">light</span><span class="when-dark">dark</span></div>
`;
const measureDevice = `
  setTimeout(() => {
    document.getElementById("results").textContent = btoa(JSON.stringify({
      device: matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
      shown: [...document.querySelectorAll(".help span")].filter((s) => s.getBoundingClientRect().width > 0).map((s) => s.textContent),
    }));
  }, 100);
`;
test("the theme that matches the device names the device's own setting alone", { skip: !browser && "Chrome/Chromium is not installed" }, () => {
  const { device, shown } = inspect(1280, 800, deviceFixture, measureDevice);
  assert.deepEqual(shown, [device]);
});

// The Dashboard's trend (views/dashboard/charts.rs) with the places the core gives its dates: 14
// days between 46 and 538 of 560, every second one and the last named.
const trendDates = Array.from({ length: 14 }, (_, i) => [46 + (492 * i) / 13, `${16 + i}-Dec`])
  .filter((_, i) => i % 2 === 0 || i === 13);
const trendFixture = `
  <template id="screen-nav" data-title="Dashboard" data-subtitle="Tablet test"></template>
  <div class="split" style="margin-top:16px"><div class="card"><div class="sectit">Sales — last 14 days</div><svg class="chart" viewBox="0 0 560 230" width="100%" height="230" role="img" xmlns="http://www.w3.org/2000/svg" font-size="11" font-family="Segoe UI, sans-serif">${
    trendDates.map(([x, date]) => `<text class="date" x="${x.toFixed(1)}" y="223" text-anchor="middle" fill="var(--mut)">${date}</text>`).join("")
  }</svg></div><div class="card"></div></div>
`;
const measureTrend = `
  setTimeout(() => {
    const box = (element) => {
      const r = element.getBoundingClientRect();
      return {left: r.left, right: r.right};
    };
    document.getElementById("results").textContent = btoa(JSON.stringify({
      chart: box(document.querySelector("svg.chart")),
      dates: [...document.querySelectorAll("text.date")].map((text) => ({text: text.textContent, ...box(text)})),
    }));
  }, 100);
`;

for (const [orientation, width, height] of [["portrait", 800, 1280], ["landscape", 1280, 800]]) {
  test(`tablet ${orientation}: the trend chart shows every date whole and apart`, { skip: !browser && "Chrome/Chromium is not installed" }, () => {
    const { chart, dates } = inspect(width, height, trendFixture, measureTrend);
    assert.equal(dates.at(-1).text, "29-Dec");
    dates.forEach((date, i) => {
      assert.ok(date.left >= chart.left && date.right <= chart.right, `${date.text} is cut off`);
      if (i) assert.ok(dates[i - 1].right < date.left, `${dates[i - 1].text} and ${date.text} touch`);
    });
  });
}
