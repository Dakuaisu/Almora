// Transport only: send the clicked action and its fields to Rust, show the HTML it returns.
// No prices, totals, validation or state live here. Generic behaviours, all driven by markup
// Rust renders: <template id="screen-modal"> (data-dismiss), data-live forms (data-flush),
// data-search inputs, data-copy, data-set buttons, data-upper boxes.
const invoke = window.__TAURI__.core.invoke;
const view = document.getElementById("view");
const nav = document.getElementById("nav");
const overlay = document.getElementById("overlay");
const mount = document.getElementById("modalmount");

function note(text, alert) {
  const div = document.createElement("div");
  div.className = "help no-print";
  if (alert) div.setAttribute("role", "alert");
  div.textContent = text;
  // An open dialog covers the screen: its own body shows the note.
  const body = overlay?.classList.contains("show") && mount?.querySelector(".modal .body");
  (body || view).prepend(div);
}

// Shows the modal Rust rendered in this response, or closes any open one.
function syncModal() {
  if (!mount || !overlay) return;
  const modal = view.querySelector("#screen-modal");
  mount.replaceChildren(...(modal ? [modal.content] : []));
  overlay.classList.toggle("show", Boolean(modal));
  const key = mount.querySelector(".modal[data-guard]")?.dataset.guard;
  guarded = key ? { key, dirty: guarded?.key === key && guarded.dirty } : null;
}

// A dialog Rust marks data-guard (the HTML's `guard`) asks before Esc or the backdrop throws
// away what was typed: the first edit, change or button press in its body marks it, the same
// dialog drawn again keeps the mark, and its <template data-discard> holds the question.
let guarded = null;
function markGuarded(event) {
  const target = event.target;
  if (!guarded || !target.closest?.(".modal[data-guard] .body")) return;
  if (event.type === "click" && !target.closest("button")) return;
  guarded.dirty = true;
}

function askDiscard() {
  const form = mount.querySelector(".modal[data-guard]");
  form.hidden = true;
  mount.append(form.querySelector("template[data-discard]").content.cloneNode(true));
}

function answerDiscard(discard) {
  const question = mount?.querySelector("[data-discard-question]");
  if (!question) return;
  question.remove();
  const form = mount.querySelector(".modal[data-guard]");
  form.hidden = false;
  if (discard) return act(form.querySelector(".x[data-action]"));
}

async function run(command, args, source) {
  if (timers.size) await sendEdits(source);
  return show(invoke(command, args));
}

// Shows a screen Rust rendered (or the error it refused with).
async function show(pending) {
  try {
    const html = await pending;
    collapseSearch();
    view.innerHTML = html;
    const screen = view.querySelector("#screen-nav");
    nav.replaceChildren(screen.content);
    forgetOnNewSession(view.querySelector("#screen-session"));
    remember(screen.dataset.tab);
    document.getElementById("ttl").textContent = screen.dataset.title;
    document.getElementById("tsub").textContent = screen.dataset.subtitle;
    const actions = view.querySelector("#screen-actions");
    document.getElementById("top-actions").replaceChildren(...(actions ? [actions.content] : []));
    syncModal();
    const session = view.querySelector("#screen-session");
    if (session) {
      document.getElementById("bizline").textContent = session.dataset.account;
      document.getElementById("synctxt").textContent = session.dataset.authority;
      document.getElementById("syncdot").className = session.dataset.dot;
    }
    const theme = view.querySelector("#screen-theme");
    if (theme && document.documentElement) {
      document.documentElement.setAttribute("data-theme", theme.dataset.theme);
    }
    if (theme) document.body?.classList?.toggle("privon", theme.dataset.privacy === "on");
    paper();
  } catch (error) {
    note(String(error), true);
  }
}

// A page with #printable prints as the HTML's print windows do: the app's styles are for the
// screen only, paper gets the window's own rules, and the document has the page's print title
// (the dialog names the PDF after it) until the next page is drawn.
const appTitle = document.title;
function paper() {
  const printable = view.querySelector("#printable");
  for (const link of document.querySelectorAll?.('link[rel="stylesheet"]') ?? []) {
    link.media = printable ? "screen" : "all";
  }
  const plain = printable?.dataset?.paper === "plain";
  for (const [id, on] of [["paper", printable && !plain], ["paper-plain", printable && plain]]) {
    const sheet = document.getElementById(id);
    if (sheet) sheet.media = on ? "print" : "not all";
  }
  document.title = view.querySelector('[data-action="print"][data-title]')?.dataset.title || appTitle;
}

// Android's Back key (MainActivity asks the page): an open suggestion list or dialog closes as
// Esc closes it, else the screen before this one comes back; on the first screen it answers
// false and the app goes to the background, keeping what is open on it.
const visited = [];
let current = null;
let sessionSeen = null;
function remember(tab) {
  if (!tab || tab === current) return;
  // Drawing the screen just left is going back to it: Close on a saved bill shows the list it
  // was opened from, and the bill is not one to come back to (a dialog in the HTML).
  if (visited[visited.length - 1] === tab) visited.pop();
  else if (current) visited.push(current);
  if (visited.length > 50) visited.shift();
  current = tab;
}
// DEC-034: the screens visited belong to the session and role (`#screen-session` names both, on
// every screen); a sign-in, sign-out, account switch or role change starts with none.
function forgetOnNewSession(line) {
  const account = line?.dataset.account ?? null;
  if (account === sessionSeen) return;
  sessionSeen = account;
  visited.length = 0;
  current = null;
}
window.almBack = () => {
  if (openSearch) {
    collapseSearch();
    return true;
  }
  if (overlay?.classList.contains("show")) {
    dismiss();
    return true;
  }
  const previous = visited.pop();
  if (!previous) return false;
  current = previous;
  run("screen", { tab: previous });
  return true;
};

function fields(form, submitter) {
  return Object.fromEntries(new FormData(form, submitter));
}

async function copy(command, copied) {
  try {
    const text = await invoke(command);
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
    } else {
      const area = document.createElement("textarea");
      area.value = text;
      document.body.append(area);
      area.select();
      document.execCommand("copy");
      area.remove();
    }
    note(copied || "Copied ✓");
  } catch (error) {
    note("Copy failed: " + String(error), true);
  }
}

// Opens a wa.me link Rust built and checked. On Windows a link too long to open whole comes
// back from Rust as its chat and message: the message is copied before the chat opens, since a
// browser taking the focus makes the clipboard refuse the write.
async function openLink(url) {
  if (window.AlmAndroid) return window.AlmAndroid.openUrl(url);
  const paste = await invoke("link_paste", { url });
  if (!paste) return invoke("open_url", { url });
  try {
    await navigator.clipboard.writeText(paste.text);
  } catch (error) {
    return note("This message is too long to open in WhatsApp here, and it could not be copied: " + String(error), true);
  }
  await invoke("open_url", { url: paste.chat });
  note("The message is copied: paste it in the WhatsApp chat that opened.");
}

async function act(element, submitter) {
  const action = element.dataset.action;
  const data = element.dataset;
  if (data.copy) return copy(data.copy, data.copied);
  if (action === "screen") {
    return run("screen", { tab: data.tab });
  }
  if (action === "print") {
    // Neither WKWebView nor Android's WebView implements window.print(): desktop asks Rust to
    // open the native dialog, Android uses the app's Kotlin print bridge. Both offer Save as PDF.
    return window.AlmAndroid
      ? window.AlmAndroid.print(data.title || document.title)
      : invoke("print_page");
  }
  if (action === "share") {
    const text = await invoke(data.command || "share_text");
    if (window.AlmAndroid) return window.AlmAndroid.share(text);
    if (navigator.share) return navigator.share({ text });
    return navigator.clipboard.writeText(text);
  }
  if (action === "file_pick") {
    // Rust opens the platform's file dialog and copies the chosen file into the app's folder.
    // Android answers with a content URI and the path Rust chose: the platform bridge copies it.
    let out;
    try {
      out = await invoke("file_pick", { q: data.q });
    } catch (error) {
      return note(String(error), true);
    }
    if (!out) return;
    if (!out.startsWith("COPY\t")) return show(Promise.resolve(out));
    const [, uri, dest, picked] = out.split("\t");
    if (!(window.AlmAndroid && window.AlmAndroid.copyIn(uri, dest))) {
      return note("The chosen file could not be copied.", true);
    }
    return run("file_picked", { q: picked });
  }
  if (action === "share_file") {
    try {
      const android = Boolean(window.AlmAndroid);
      // The macOS share sheet has no save-to-folder target: a copy to keep (data-save) is saved.
      const webShare = !android && !data.save && typeof File === "function" &&
        typeof navigator.share === "function" && typeof navigator.canShare === "function";
      const args = { id: data.id || "0", q: data.q || "" };
      const output = await invoke(data.command, { ...args, webShare: android || webShare });
      if (output == null) return;
      if (android) {
        let binary = "";
        for (let i = 0; i < output.bytes.length; i += 8192) {
          binary += String.fromCharCode(...output.bytes.slice(i, i + 8192));
        }
        if (!window.AlmAndroid.shareFile(output.name, btoa(binary))) {
          return note("Sharing failed.", true);
        }
        return;
      }
      if (webShare) {
        try {
          const file = new File([new Uint8Array(output.bytes)], output.name, { type: output.mime });
          if (navigator.canShare({ files: [file] })) {
            const words = output.title ? { title: output.title, text: output.text } : {};
            await navigator.share({ files: [file], ...words });
            return;
          }
        } catch (error) {
          if (error && error.name === "AbortError") return;
        }
      }
      const path = webShare ? await invoke(data.command, { ...args, webShare: false }) : output;
      if (path == null) return;
      if (data.chat) {
        // waInvoice, waPO: the image is saved and the customer's or supplier's chat opens to
        // attach it in.
        const chat = await invoke(data.chat, { id: args.id });
        if (chat) await openLink(chat);
        return note((data.saved || "Bill image saved") + (chat ? " — attach it in the WhatsApp chat that opened" : ""));
      }
      return note("Saved " + path);
    } catch (error) {
      if (data.fallback) {
        // No image could be made: the bill or order goes as text, as waInvoice's last branch.
        try {
          return await openLink(await invoke(data.fallback, { id: data.id || "0" }));
        } catch (fallbackError) {
          return note(String(fallbackError), true);
        }
      }
      return note(String(error), true);
    }
  }
  if (action === "open_url") {
    // Rust builds the wa.me link (for the row's data-id, if any) and checks it again before
    // opening; nothing else is opened.
    try {
      return await openLink(await invoke(data.command, data.id !== undefined ? { id: data.id } : {}));
    } catch (error) {
      return note(String(error), true);
    }
  }
  const values = element.tagName === "FORM" ? fields(element, submitter) : {};
  const args = data.payload ? { [data.payload]: values } : values;
  if (data.line) args.line = Number(data.line);
  if (data.id !== undefined) args.id = data.id;
  if (data.owner) args.owner = data.owner === "true";
  if (data.period) args.period = data.period;
  if (data.q !== undefined) args.q = data.q;
  if (data.from) args.from = data.from;
  return run(action, args, element);
}

// A live reply is one element, the form's data-target, or several, each replacing the element
// with its id, so the boxes outside them (a date, an email) are not replaced while typed in.
// The elements it replaces, each with its part (none: the reply replaces the target whole).
function replaced(target, html) {
  const holder = document.createElement("template");
  holder.innerHTML = html;
  const parts = holder.content?.children ? [...holder.content.children] : [];
  if (parts.length < 2) return [[target, null]];
  return parts.map((part) => [part.id && document.getElementById(part.id), part]).filter(([old]) => old);
}

// A word typed with an input method (Hindi typing, most Android keyboards) is composed before
// it is written: a box replaced in the middle of it gets the whole word written again. A reply
// that would replace the box is held, and the form's update goes again when the word ends.
// Number boxes are replaced as before, so the totals follow each key.
let composing = null;
const held = new Map();

// data-live forms: send the fields (plus the edited box's name) after typing pauses, then
// replace only the data-target fragment, keeping focus and caret in the box being typed in.
// A reply is dropped if the form was typed in after it was sent: that typing sends its own.
const timers = new Map();
const edits = new Map();
async function live(form, input) {
  const command = form.dataset.live;
  const edit = edits.get(form);
  // These forms are drawn again whole (a pick draws the bill again): a reply for the one drawn
  // before would draw over the new page.
  const redrawn = command === "gst_live" || command === "bill_header_live";
  const current = () => (!redrawn || form.isConnected) && edits.get(form) === edit;
  if (!current()) return;
  // Typing still pending in another form goes first: this reply may draw that form again.
  if (timers.size) await sendEdits(form);
  if (!current()) return;
  const values = fields(form);
  values._changed = input.name || "";
  const args = form.dataset.payload ? { [form.dataset.payload]: values } : values;
  try {
    const html = await invoke(command, args);
    if (!current()) return;
    const target = document.getElementById(form.dataset.target);
    if (!target) return;
    const parts = replaced(target, html);
    if (composing && parts.some(([old]) => old.contains(composing))) {
      held.set(form, input);
      return;
    }
    const focused = document.activeElement;
    const focusId = focused && focused.id;
    const caret = focused && focused.selectionStart;
    const typed = focused && focused.value;
    for (const [old, part] of parts) {
      if (part) old.replaceWith(part);
      else old.outerHTML = html;
    }
    const again = focusId && document.getElementById(focusId);
    // Only a box that was replaced takes the focus back: focusing a date box again starts its
    // entry over at the first part.
    if (again && again !== focused) {
      // The box being typed in keeps its text until it is left: "60.00" put back into a cleared
      // rate would turn a typed 14 into 1460.00.
      const shown = again.value;
      if (focused === input && shown !== typed) {
        again.value = typed;
        again.addEventListener("blur", () => {
          if (again.value === typed) again.value = shown;
        });
      }
      again.focus();
      // Email, number and date boxes have no caret to put back (setSelectionRange throws).
      const caretBox = !again.type || ["text", "search", "url", "tel", "password", "textarea"].includes(again.type);
      if (caret != null && caretBox && again.setSelectionRange) again.setSelectionRange(caret, caret);
    }
  } catch (error) {
    if (current()) note(String(error), true);
  }
}

// Keeps an open search list visible above an on-screen keyboard: the box is scrolled into the
// visible viewport and the list opens upward when there is no room for it below the box.
let openSearch = null;
function place(input, list) {
  if (input.scrollIntoView) input.scrollIntoView({ block: "center" });
  const viewport = window.visualViewport;
  if (!viewport || !input.getBoundingClientRect) return;
  const box = input.getBoundingClientRect();
  const below = viewport.offsetTop + viewport.height - box.bottom;
  const above = box.top - viewport.offsetTop;
  const need = Math.min(list.scrollHeight || 240, 240);
  list.classList.toggle("up", below < need && above > below);
}
if (window.visualViewport && window.visualViewport.addEventListener) {
  window.visualViewport.addEventListener("resize", () => {
    if (openSearch && openSearch.list.classList.contains("show")) place(openSearch.input, openSearch.list);
  });
}

function setExpanded(search, expanded) {
  search.list.classList.toggle("show", expanded);
  search.input.setAttribute("aria-expanded", String(expanded));
  search.opener.setAttribute("aria-expanded", String(expanded));
}

function collapseSearch() {
  if (!openSearch) return;
  const search = openSearch;
  openSearch = null;
  clearTimeout(search.timer);
  search.input.removeAttribute("aria-activedescendant");
  setExpanded(search, false);
  search.list.replaceChildren();
}

function highlight(search, index) {
  search.list.children[search.active]?.setAttribute("aria-selected", "false");
  search.active = index;
  const option = search.list.children[index];
  option.setAttribute("aria-selected", "true");
  search.input.setAttribute("aria-activedescendant", option.id);
  option.scrollIntoView({ block: "nearest" });
}

async function searchResults(search, direction) {
  const { input, list, query } = search;
  try {
    const html = await invoke(input.dataset.search, { q: query, field: input.name });
    if (openSearch !== search) return;
    if (!input.isConnected || input.value !== query || !html) return collapseSearch();
    list.innerHTML = html;
    const count = list.children.length;
    if (!count) return collapseSearch();
    for (let i = 0; i < count; i++) list.children[i].id = `${list.id}-option-${i}`;
    setExpanded(search, true);
    place(input, list);
    if (direction) highlight(search, direction > 0 ? 0 : count - 1);
  } catch (error) {
    if (openSearch !== search) return;
    collapseSearch();
    note(String(error), true);
  }
}

function startSearch(input, { delay = 0, direction = 0 } = {}) {
  collapseSearch();
  const box = input.closest(".autobox");
  const list = box.querySelector(".autolist");
  const opener = box.querySelector("button[data-search-open]");
  const search = { box, input, list, opener, query: input.value, active: -1 };
  openSearch = search;
  if (delay) search.timer = setTimeout(() => searchResults(search, direction), delay);
  else return searchResults(search, direction);
}

// A picked option fills named fields of its form (data-fill is a query string), then submits
// the form with the option's data-submit intent, or else sends the form's live update.
function pick(option) {
  const search = openSearch;
  if (!search || !search.list.contains(option)) return;
  if (search.input.value !== search.query) return collapseSearch();
  const form = option.closest("form");
  if (document.activeElement === option) search.input.focus();
  collapseSearch();
  const hidden = [];
  for (const [name, value] of new URLSearchParams(option.dataset.fill)) {
    const box = form.elements.namedItem(name);
    if (box) box.value = value;
    if (box?.type === "hidden") hidden.push(name);
  }
  search.input.dataset.picked = hidden.join(",");
  if (option.dataset.submit) {
    // A temporary hidden intent: act() reads the fields synchronously before it awaits.
    const intent = document.createElement("input");
    intent.type = "hidden";
    intent.name = "intent";
    intent.value = option.dataset.submit;
    form.append(intent);
    const sent = act(form);
    intent.remove();
    return sent;
  }
  if (form.dataset.live) return liveNow(form, search.input);
}

// Typing over a picked name drops the pick's hidden fields (its id), as the HTML's autocomplete
// does: a payment or bill never goes to the one picked before. Visible fields stay as shown.
function dropPick(input) {
  const picked = input.dataset.picked;
  if (!picked) return;
  delete input.dataset.picked;
  const form = input.closest?.("form");
  for (const name of picked.split(",")) {
    const box = form?.elements.namedItem(name);
    if (box) box.value = "";
  }
}

// A box Rust marks data-upper shows what is typed in capitals, as the HTML's GSTIN box does;
// a word being composed is left alone until it ends. True when the box changed.
function upper(input) {
  const value = input.value.toUpperCase();
  if (value === input.value) return false;
  const { selectionStart: start, selectionEnd: end } = input;
  input.value = value;
  if (start != null && input.setSelectionRange) input.setSelectionRange(start, end);
  return true;
}

// The live form a box sends: a box outside its form tag (New Bill's loading charge) names it.
function liveForm(input) {
  return input.form?.dataset.live !== undefined ? input.form : input.closest?.("form[data-live]");
}

function onInput(event) {
  markGuarded(event);
  const input = event.target;
  if (input.dataset?.upper !== undefined && !event.isComposing) upper(input);
  const form = liveForm(input);
  if (input.dataset.search) {
    dropPick(input);
    startSearch(input, { delay: 150 });
    // A name typed in New Bill's header updates the bill as well. A search box in a form
    // without data-flush, or inside the fragment its form draws (Edit Bill), sends nothing more.
    const drawn = form && document.getElementById(form.dataset.target);
    if (form?.dataset.flush === undefined || drawn?.contains(input)) return;
  }
  if (!form) return;
  edits.set(form, (edits.get(form) || 0) + 1);
  clearTimeout(timers.get(form)?.timer);
  const send = () => {
    clearTimeout(timer);
    timers.delete(form);
    return live(form, input);
  };
  const timer = setTimeout(send, 250);
  timers.set(form, Object.assign(send, { timer }));
}

// An action taken before the typing pause ends sends the typed bill lines first, or Save would
// keep their old values. The form being submitted sends its own fields.
async function sendEdits(source) {
  for (const [form, send] of [...timers]) {
    if (form === source) {
      clearTimeout(send.timer);
      timers.delete(form);
    } else if (form.dataset.live === "bill_live" || form.dataset.flush !== undefined) {
      await send();
    }
  }
}

// A data-set button fills named fields of its form with the values Rust rendered (a query
// string) and sends that form's live update at once.
function setFields(button) {
  const form = button.closest("form");
  if (!form) return;
  let first = null;
  for (const [name, value] of new URLSearchParams(button.dataset.set)) {
    const box = form.elements.namedItem(name);
    if (!box) continue;
    box.value = value;
    first = first || box;
  }
  if (!first || !form.dataset.live) return;
  return liveNow(form, first);
}

// The form's live update at once, in place of any still waiting for the typing pause.
function liveNow(form, box) {
  edits.set(form, (edits.get(form) || 0) + 1);
  clearTimeout(timers.get(form)?.timer);
  timers.delete(form);
  return live(form, box);
}

function dismissOutside(target) {
  if (openSearch && !openSearch.box.contains(target)) collapseSearch();
}

function onFocusOut(event) {
  if (openSearch?.box.contains(event.target)) dismissOutside(event.relatedTarget);
}

function onSearchKey(event) {
  if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
  const box = event.target.closest(".autobox");
  if (!box) return;
  const search = openSearch?.box === box ? openSearch : null;
  if ((event.key === "Escape" || event.key === "Tab") && search) {
    if (event.key === "Escape") {
      event.preventDefault();
      if (search.list.contains(event.target)) search.input.focus();
    }
    return collapseSearch();
  }
  if (event.shiftKey) return;
  const input = box.querySelector("input[data-search]");
  if (event.key === "Enter" && event.target === input && search?.active >= 0) {
    event.preventDefault();
    return pick(search.list.children[search.active].querySelector("button[data-fill]"));
  }
  const direction = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
  if (!direction) return;
  event.preventDefault();
  if (event.target !== input) input.focus();
  if (!search?.list.children.length || search.query !== input.value) {
    return startSearch(input, { direction });
  }
  const last = search.list.children.length - 1;
  const next = search.active < 0 ? (direction > 0 ? 0 : last) : search.active + direction;
  highlight(search, Math.min(last, Math.max(0, next)));
}

// Esc and the dimmed backdrop close a dialog as its × does (the HTML's dismissModal), once any
// open suggestion list has closed. A guarded dialog with something typed asks first; Edit Bill
// and Cancel Bill mark the control that decides with data-dismiss. On the question, they keep
// editing.
function dismiss() {
  if (mount?.querySelector("[data-discard-question]")) return answerDiscard(false);
  const ask = overlay.querySelector(".modal [data-dismiss]");
  if (ask) return ask.click();
  if (guarded?.dirty) return askDiscard();
  const close = overlay.querySelector(".modal .x[data-action]");
  if (close) return act(close);
}

// Alt+<letter> presses the control Rust marks data-alt-key with that letter (New Bill's Alt+N).
// On a Mac, Option+N types "˜", so the key's code is read first, as the HTML does (L11647).
function altKey(event) {
  if (!event.altKey || event.ctrlKey || event.metaKey || event.isComposing) return false;
  const letter = /^Key[A-Z]$/.test(event.code || "") ? event.code.slice(3).toLowerCase()
    : String(event.key || "").toLowerCase();
  if (!/^[a-z]$/.test(letter)) return false;
  const target = document.querySelector?.(`[data-alt-key="${letter}"][data-action]`);
  if (!target) return false;
  event.preventDefault();
  // Over an open dialog it does nothing: the screen drawn again would drop the dialog and what
  // was typed in it, which the HTML keeps.
  if (!overlay?.classList.contains("show")) act(target);
  return true;
}

// A form whose first submit button is disabled has no Enter (the HTML's boxes are in no form).
// Chrome's date box and select skip a disabled first button and press the next one.
function noEnter(event) {
  const box = event.target;
  if (event.key !== "Enter" || event.isComposing || !box.form || !["INPUT", "SELECT"].includes(box.tagName)) return;
  const first = [...box.form.elements].find((element) => element.type === "submit");
  if (first?.disabled) event.preventDefault();
}

function onKey(event) {
  if (event.key === "Escape" && !event.isComposing && !openSearch && overlay?.classList.contains("show")) {
    event.preventDefault();
    return dismiss();
  }
  if (altKey(event)) return;
  const searched = onSearchKey(event);
  if (!event.defaultPrevented) noEnter(event);
  return searched;
}

function onClick(event) {
  dismissOutside(event.target);
  const answer = event.target.closest?.("button[data-discard]");
  if (answer?.dataset.discard !== undefined) return answerDiscard(answer.dataset.discard === "yes");
  markGuarded(event);
  const option = event.target.closest("button[data-fill]");
  if (option) return pick(option);
  const opener = event.target.closest("button[data-search-open]");
  if (opener?.dataset.searchOpen !== undefined) {
    const input = opener.closest(".autobox").querySelector("input[data-search]");
    opener.focus();
    if (openSearch?.input === input && openSearch.query === input.value && openSearch.list.children.length) {
      return collapseSearch();
    }
    return startSearch(input);
  }
  const setter = event.target.closest("button[data-set]");
  if (setter?.dataset.set !== undefined) return setFields(setter);
  const target = event.target.closest("button[data-action],button[data-copy]");
  if (target) return act(target);
}

function onSubmit(event) {
  event.preventDefault();
  act(event.target, event.submitter);
}

const app = document.getElementById("app");
app.addEventListener("click", onClick);
app.addEventListener("pointerdown", (event) => dismissOutside(event.target));
app.addEventListener("mousedown", (event) => {
  if (event.target.closest("button[data-fill],button[data-search-open]")) event.preventDefault();
});
app.addEventListener("focusout", onFocusOut);
document.addEventListener("compositionstart", (event) => {
  const mode = event.target.getAttribute?.("inputmode");
  composing = mode === "decimal" || mode === "numeric" ? null : event.target;
});
document.addEventListener("compositionend", (event) => {
  const box = event.target;
  composing = null;
  const form = liveForm(box);
  if (box.dataset?.upper !== undefined && upper(box) && form && !held.has(form)) held.set(form, box);
  const waiting = [...held];
  held.clear();
  for (const [heldForm, input] of waiting) if (heldForm.isConnected) liveNow(heldForm, input);
});
// On document, as the HTML (L1599): opening a dialog removes the button that was pressed, and
// the focus falls to the body.
document.addEventListener("keydown", onKey);
for (const root of [view, overlay]) {
  if (!root) continue;
  root.addEventListener("submit", onSubmit);
  root.addEventListener("input", onInput);
}
if (overlay) {
  overlay.addEventListener("mousedown", (event) => {
    if (event.target === overlay) dismiss();
  });
}

app.addEventListener("change", (event) => {
  markGuarded(event);
  const input = event.target;
  if (input.dataset.search) return;
  if (input.closest("form[data-live]")?.dataset.live === "gst_live") onInput(event);
});

// The device's local calendar date and its offset from UTC in minutes; Rust parses them and
// owns every date and time rule.
const now = new Date();
const pad = (n) => String(n).padStart(2, "0");
// On Android the page can load before the app has finished opening this device's files; the
// first start is retried until the app's state is there.
async function begin(args, tries) {
  try {
    return await invoke("start", args);
  } catch (error) {
    if (tries > 0 && String(error).includes("state not managed")) {
      await new Promise((resolve) => setTimeout(resolve, 250));
      return begin(args, tries - 1);
    }
    throw error;
  }
}
show(
  begin(
    {
      today: `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`,
      offset: -now.getTimezoneOffset(),
    },
    120,
  ),
);
