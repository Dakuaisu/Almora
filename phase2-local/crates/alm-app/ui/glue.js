// Transport only: send the clicked action and its fields to Rust, show the HTML it returns.
// No prices, totals, validation or state live here. Generic behaviours, all driven by markup
// Rust renders: <template id="screen-modal"> (data-dismiss), <template id="screen-toast"> (what
// the last action did; data-kind), data-live forms (data-flush,
// data-leave), data-search inputs, data-copy, data-set buttons (data-enter), data-upper and data-select boxes, data-focus,
// data-keep, data-drop, data-once, data-list, data-typed and data-leaving, and
// <template id="screen-next"> (what the page does by itself once it shows).
const invoke = window.__TAURI__.core.invoke;
const view = document.getElementById("view");
const nav = document.getElementById("nav");
const overlay = document.getElementById("overlay");
const mount = document.getElementById("modalmount");

// The HTML's toast (L1407): a message over the page and any dialog, gone by itself, a long one
// later than a short one. A refusal takes the place of the one before it.
const toasts = document.getElementById("toasts");
let refusal = null;
function note(text, alert) {
  const toast = document.createElement("div");
  toast.className = alert ? "toast warn" : "toast good";
  toast.setAttribute("role", alert ? "alert" : "status");
  toast.textContent = text;
  if (alert) {
    refusal?.remove?.();
    refusal = toast;
  }
  toasts.append(toast);
  setTimeout(() => toast.remove?.(), Math.max(2600, text.length * 80));
}

// Rust names the wrong box as "FIELD\tid\tmessage" (as file_pick uses "COPY\t...").
function refusalOf(error) {
  const text = String(error);
  if (!text.startsWith("FIELD\t")) return { id: null, text };
  const [, id, ...rest] = text.split("\t");
  return { id, text: rest.join("\t") };
}
const refusedBox = (id, edit) => (id && document.getElementById(id)) || edit?.input;
function focusBox(box) {
  if (!box) return;
  box.scrollIntoView?.({ block: "center" });
  box.focus?.();
  box.select?.();
}

// Shows the modal Rust rendered in this response, or closes any open one.
function syncModal() {
  if (!mount || !overlay) return;
  const modal = view.querySelector("#screen-modal");
  mount.replaceChildren(...(modal ? [modal.content] : []));
  overlay.classList.toggle("show", Boolean(modal));
  const modalEl = mount.querySelector(".modal[data-guard]");
  const key = modalEl?.dataset.guard;
  guarded = key
    ? { key, dirty: (guarded?.key === key && guarded.dirty) || modalEl.dataset.dirty !== undefined }
    : null;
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

// What changes Rust's state goes one request at a time, in the order it was asked for.
let queue = Promise.resolve();
let queued = 0;
function inTurn(request) {
  queued += 1;
  const done = () => { queued -= 1; };
  const answer = queued === 1
    ? new Promise((resolve, reject) => {
        try {
          Promise.resolve(request()).then(resolve, reject);
        } catch (error) {
          reject(error);
        }
      })
    : queue.then(request);
  queue = answer.then(done, done);
  return answer;
}

async function run(command, args, source, submitter) {
  const asked = typing;
  const drop = submitter?.dataset?.drop ?? source?.dataset?.drop;
  const skip = drop === "self" ? source?.closest?.("form") : source;
  const waiting = waitingEdits(skip);
  if (waiting.length) {
    // A data-leave box saves by itself: a refusal nobody has been told of yet stops even that.
    const unsaid = waiting.some((edit) => leaves(edit.form) && !(edit.refused?.noted && edit.at <= edit.sent));
    const refused = (await Promise.all(waiting.map(sendOne))).find(Boolean);
    // Nothing that would draw the screen again goes while something typed is refused, unless
    // the control throws the text away on purpose (data-drop, or data-drop="self" on its line).
    if (refused && (drop !== "" || unsaid)) {
      refused.noted = true;
      focusBox(refusedBox(refused.id, refused.edit));
      return note(refused.text, true);
    }
  }
  const shown = await show(inTurn(() => invoke(command, args)), asked, source);
  // Opening a screen draws at once; background sync asks the authority without waiting.
  if (command === "screen" && shown && syncCmd) syncNow();
  return shown;
}

// Background sync (HTML L9566-9660, L9806-9811): enabled by #screen-session[data-sync].
// Runs outside inTurn so typing, dialogs and screen switches never wait for the network.
let syncCmd = null;
let syncing = false;
let manualCheck = false;
let pollTimer = null;
let visTimer = null;

function applyFooter(authority, dot) {
  const txt = document.getElementById("synctxt");
  const dotEl = document.getElementById("syncdot");
  if (txt && authority != null) txt.textContent = authority;
  if (dotEl && dot != null) dotEl.className = dot;
}

function dirtyField(el) {
  if (!el || el.disabled || el.readOnly) return false;
  if (el.closest?.("form[data-flush]")) return false;
  const tag = (el.tagName || "").toUpperCase();
  const type = (el.type || "").toLowerCase();
  if (type === "hidden" || type === "button" || type === "submit" || type === "reset") return false;
  if (type === "checkbox" || type === "radio") return el.checked !== el.defaultChecked;
  if (tag === "SELECT") {
    const opts = [...(el.options ?? [])];
    const hasDefault = opts.some((o) => o.defaultSelected);
    // A select drawn without a chosen option lands on index 0; treat that as unchanged.
    return hasDefault ? opts.some((o) => o.selected !== o.defaultSelected) : el.selectedIndex > 0;
  }
  return el.value !== el.defaultValue;
}

// Something is typed on the page that no form has sent.
const typedHere = () => [...(view.querySelectorAll?.("input, textarea, select") ?? [])].some(dirtyField);

// Never draw over work in progress (HTML L9616-9620): open dialog, focused box, typing waiting,
// IME composition, open suggestion list, un-flushed edited control, open <details>, printable
// view, or markup Rust marks data-busy.
function busy() {
  if (overlay?.classList.contains("show")) return true;
  const ae = document.activeElement;
  if (ae && /^(INPUT|SELECT|TEXTAREA)$/.test(ae.tagName || "")) return true;
  if (unsent.size > 0 || composing || openSearch) return true;
  for (const edit of edits.values()) {
    if (edit.changed.size || edit.inflight || edit.queued || edit.refused) return true;
  }
  if (view.querySelector("[data-busy]")) return true;
  if (view.querySelector("#printable")) return true;
  if (view.querySelector("details[open]")) return true;
  return typedHere();
}

function stopSync() {
  if (pollTimer != null) clearTimeout(pollTimer);
  if (visTimer != null) clearTimeout(visTimer);
  pollTimer = null;
  visTimer = null;
}

function schedulePoll() {
  if (pollTimer != null) clearTimeout(pollTimer);
  pollTimer = null;
  if (!syncCmd) return;
  pollTimer = setTimeout(() => {
    pollTimer = null;
    if (!syncCmd) return;
    if (document.hidden) schedulePoll();
    else syncNow();
  }, 60000);
}

async function syncNow(manual = false) {
  if (manual) manualCheck = true;
  if (!syncCmd || syncing) return;
  if (visTimer != null) clearTimeout(visTimer);
  visTimer = null;
  if (pollTimer != null) clearTimeout(pollTimer);
  pollTimer = null;
  syncing = true;
  const cmd = syncCmd;
  try {
    const asked = current;
    const reply = await invoke(cmd, { tab: asked || "" });
    if (!reply || typeof reply !== "object") return;
    const wasManual = manualCheck;
    manualCheck = false;
    applyFooter(reply.authority, reply.dot);
    // What a busy screen's header says moves on without the screen being drawn again.
    if (reply.subtitle != null && current === asked) {
      document.getElementById("tsub").textContent = reply.subtitle;
    }
    if (reply.toast) note(reply.toast, !reply.toast_good);
    if (reply.force && reply.html) {
      await show(Promise.resolve(reply.html), typing, null, { force: true });
    } else if (reply.changed && !busy()) {
      const tab = current;
      if (tab) {
        await show(
          inTurn(() => (current === tab && !busy() ? invoke("screen", { tab }) : null)),
          typing,
          null,
          { background: true, tab },
        );
      }
    } else if (wasManual && !reply.toast && reply.status_note) {
      note(reply.status_note, true);
    }
  } catch {
    if (manualCheck) {
      manualCheck = false;
      note("Still no connection. Try again once connected.", true);
    }
    // Background sync errors leave the screen and footer alone until the next check.
  } finally {
    syncing = false;
    if (syncCmd) schedulePoll();
  }
}

// The value of data-list names what a list shows (its search). Drawn again under the same name it
// keeps its place; under another it starts at its top.
const lists = () => [...(view.querySelectorAll?.("[data-list]") ?? [])];
function listPlaces() {
  const places = lists().map((list) => [list.dataset.list, list.scrollTop, list.scrollLeft]);
  return () => {
    for (const list of lists()) {
      const [, top, left] = places.find(([name]) => name === list.dataset.list) ?? [null, 0, 0];
      list.scrollTop = top;
      list.scrollLeft = left;
    }
  };
}

// Shows a screen Rust rendered (or the error it refused with).
async function show(pending, asked = typing, source, options = {}) {
  try {
    const html = await pending;
    if (html == null) return false;
    if (options.background && (busy() || current !== options.tab)) return false;
    const late = options.force ? [] : typedSince(asked);
    const { id: focusId } = document.activeElement ?? {};
    const from = current;
    const viewScroll = view.scrollTop;
    const hadModal = Boolean(overlay?.classList.contains("show"));
    const innerScroll = [...(view.querySelectorAll?.(".tbl-wrap, #rate-picker") ?? [])]
      .map((el) => [el.scrollTop, el.scrollLeft]);
    const keepPlaces = listPlaces();
    const dialog = mount?.querySelector(".modal .body");
    const [title, scrolled] = [dialog?.parentNode?.ariaLabel, dialog?.scrollTop];
    collapseSearch();
    if (options.force) {
      for (const edit of edits.values()) clearTimeout(edit.timer);
      edits.clear();
      held.clear();
      composing = null;
      guarded = null;
    }
    view.innerHTML = html;
    const screen = view.querySelector("#screen-nav");
    nav.replaceChildren(screen.content);
    // On a phone the menu is a row that scrolls: the open screen stays in sight.
    const chosen = nav.querySelector?.(".on")?.getBoundingClientRect?.();
    if (chosen) {
      const row = nav.getBoundingClientRect();
      nav.scrollLeft += chosen.left - row.left - (row.width - chosen.width) / 2;
    }
    forgetOnNewSession(view.querySelector("#screen-session"));
    remember(screen.dataset.tab);
    document.getElementById("ttl").textContent = screen.dataset.title;
    document.getElementById("tsub").textContent = screen.dataset.subtitle;
    const actions = view.querySelector("#screen-actions");
    document.getElementById("top-actions").replaceChildren(...(actions ? [actions.content] : []));
    syncModal();
    const hasModal = Boolean(overlay?.classList.contains("show"));
    const session = view.querySelector("#screen-session");
    if (session) {
      document.getElementById("bizline").textContent = session.dataset.account;
      applyFooter(session.dataset.authority, session.dataset.dot);
      syncCmd = session.dataset.sync || null;
      if (!syncCmd) stopSync();
      else if (!syncing && pollTimer == null) schedulePoll();
    }
    const theme = view.querySelector("#screen-theme");
    if (theme && document.documentElement) {
      document.documentElement.setAttribute("data-theme", theme.dataset.theme);
    }
    if (theme) document.body?.classList?.toggle("privon", theme.dataset.privacy === "on");
    paper();
    // Another screen starts at its top (go, L2169); the same screen and dialog keep their place.
    // Inner lists keep their place on background redraws and while opening or closing a dialog;
    // filters and searches still start at the top.
    if (current !== from) view.scrollTop = 0;
    else if (viewScroll) view.scrollTop = viewScroll;
    if (current === from && (options.background || hadModal || hasModal)) {
      const nextInner = view.querySelectorAll?.(".tbl-wrap, #rate-picker") ?? [];
      for (let i = 0; i < nextInner.length && i < innerScroll.length; i++) {
        nextInner[i].scrollTop = innerScroll[i][0];
        nextInner[i].scrollLeft = innerScroll[i][1];
      }
    }
    if (current === from) keepPlaces();
    const again = mount?.querySelector(".modal .body");
    if (scrolled && again?.parentNode?.ariaLabel === title) again.scrollTop = scrolled;
    refusal?.remove?.();
    refusal = null;
    const said = view.querySelector("#screen-toast");
    if (said?.dataset?.kind) note(said.content.textContent, said.dataset.kind === "warn");
    unsent.clear();
    moveEdits();
    if (!options.force) enter(current === from && focusId);
    for (const typed of late) putBack(typed);
    // A row Rust lets go of (data-leaving) stays only if something typed meanwhile is back in it.
    for (const row of view.querySelectorAll?.("[data-leaving]") ?? []) {
      if (![...unsent.keys()].some((id) => row.contains(document.getElementById(id)))) row.remove();
    }
    const next = view.querySelector("#screen-next");
    if (next?.dataset?.action) act(next);
    return true;
  } catch (error) {
    const { id, text } = refusalOf(error);
    const edit = source && edits.get(source);
    const box = id
      ? document.getElementById(id)
      : (edit && (edit.refused || edit.changed.size) && edit.form.isConnected !== false ? edit.input : null);
    focusBox(box);
    note(text, true);
    return false;
  }
}

// The box a new page is typed in first: the one Rust marks data-focus (a picked item's quantity,
// L3676), else the one left, on the same screen. Never one behind a dialog.
function enter(focusId) {
  const root = overlay?.classList.contains("show") ? mount : view;
  const left = focusId ? document.getElementById(focusId) : null;
  const next = root?.querySelector("[data-focus]");
  if (next) next.focus?.();
  else if (root?.contains?.(left)) refocus(left);
}

// A suggestion list opens when its box is entered (the HTML's `autocomplete`, L1646), not when
// the page itself puts the focus back.
let putting = false;
function refocus(box) {
  putting = true;
  box.focus?.();
  putting = false;
}

// A page with #printable prints as the HTML's print windows do: the app's styles are for the
// screen only, paper gets the window's own rules, and the document has the page's print title
// (the dialog names the PDF after it) until the next page is drawn.
const appTitle = document.title;
const PAPER_CSS = {
  paper: "@page{margin:0}body{margin:0;padding:10mm}#side,#top,#overlay,#toasts,#view>:not(#printable){display:none}.invoice .num{text-align:center}.invoice table{border-collapse:collapse}",
  "paper-plain": "body{margin:0}#side,#top,#overlay,#toasts,#view>:not(#printable){display:none}",
};
function paperSheet(id) {
  const existing = document.getElementById(id);
  if (existing) return existing;
  if (!document.head?.append) return null;
  const sheet = document.createElement("style");
  sheet.id = id;
  sheet.media = "not all";
  sheet.textContent = PAPER_CSS[id];
  document.head.append(sheet);
  return sheet;
}
function paper() {
  const printable = view.querySelector("#printable");
  for (const link of document.querySelectorAll?.('link[rel="stylesheet"]') ?? []) {
    link.media = printable ? "screen" : "all";
  }
  const plain = printable?.dataset?.paper === "plain";
  for (const [id, on] of [["paper", printable && !plain], ["paper-plain", printable && plain]]) {
    const sheet = paperSheet(id);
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
  run("screen", { tab: previous }, { dataset: { drop: "" } });
  return true;
};

function fields(form, submitter) {
  return Object.fromEntries(new FormData(form, submitter));
}

async function copy(command, copied) {
  let text;
  try {
    text = await invoke(command);
  } catch (error) {
    // Nothing to copy, in Rust's words.
    return note(String(error), true);
  }
  try {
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

// A new version of the app takes the place of this one, and ends the page. It goes outside inTurn,
// so the button to go on without it still answers. What comes back is the page to show since
// nothing was installed, or nothing; on Android first "INSTALL\t...", for the bridge to give the
// file Rust checked to the system's installer, whose answer comes to almInstalled.
async function install(command, args) {
  let out;
  try {
    out = await invoke(command, args);
  } catch (error) {
    return note(String(error), true);
  }
  if (!out) return;
  if (out.startsWith("INSTALL\t")) return window.AlmAndroid.install(out.endsWith("\task"));
  if ((await show(Promise.resolve(out))) && syncCmd) syncNow();
}
window.almInstalled = (answer) => install("update_done", { q: answer });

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

// A control Rust marks data-once saves something: until its answer is drawn, pressing it again or
// sending its form in any other way does nothing. A press is known by its markup, not by its
// element, which may be drawn again meanwhile; the mark's value tells rows apart.
const saving = new Set();
function saves(element) {
  const controls = element.tagName === "FORM" ? Array.from(element.elements ?? []) : [element];
  const once = controls.find((control) => control.dataset?.once !== undefined)?.dataset.once;
  const { action, id, q } = element.dataset;
  return once === undefined ? null : JSON.stringify([action, id, q, once]);
}

async function act(element, submitter) {
  const save = saves(element);
  if (save && saving.has(save)) return;
  if (!save || (submitter ?? element).dataset.once === undefined) return perform(element, submitter);
  saving.add(save);
  try {
    return await perform(element, submitter);
  } finally {
    saving.delete(save);
  }
}

async function perform(element, submitter) {
  const action = element.dataset.action;
  const data = element.dataset;
  if (data.copy) return copy(data.copy, data.copied);
  if (action === "screen") {
    return run("screen", { tab: data.tab }, element);
  }
  if (action === "sync_now") {
    if (syncCmd) syncNow(true);
    return;
  }
  if (action === "install") return install(data.command, data.q === undefined ? {} : { q: data.q });
  if (action === "print") {
    // A button that names the page to print (data-tab) shows it first and prints it at once, as
    // the HTML's print window does; what Rust refuses to draw is not printed.
    if (data.tab && !(await run("screen", { tab: data.tab }, element))) return;
    if (data.said) note(data.said);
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
    // A control that names another dialog (data-command) gets its answer in the same way.
    let out;
    try {
      out = await invoke(data.command || "file_pick", { q: data.q });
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
      return note(data.saved || "Saved " + path);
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
  const changed = changedIn(element);
  if (changed) values._changed = changed;
  const args = data.payload ? { [data.payload]: values } : values;
  if (data.line) args.line = Number(data.line);
  if (data.id !== undefined) args.id = data.id;
  if (data.owner) args.owner = data.owner === "true";
  if (data.period) args.period = data.period;
  if (data.q !== undefined) args.q = data.q;
  if (data.from) args.from = data.from;
  if (data.typed !== undefined) args.typed = typedHere();
  return run(action, args, element, submitter);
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

// What is typed and not held by Rust yet, by the box's id: a page or part drawn meanwhile has an
// older text in that box.
const unsent = new Map();
let typing = 0;
let lastTyped = null;
function typedIn(input) {
  typing += 1;
  lastTyped = input.id;
  if (input.id && input.type !== "checkbox") unsent.set(input.id, { text: input.value, at: typing });
}

// data-live forms: send the fields after typing pauses, then replace only the data-target
// fragment, keeping focus and selection in the box being typed in. `_changed` names the boxes
// edited since Rust last took them, the last one last: a rate and a quantity typed in one go
// both count. At most one request is running and one waiting per form.
const edits = new Map();
function edited(form, input) {
  const edit = edits.get(form) || { form, changed: new Map(), sent: 0 };
  edits.set(form, edit);
  edit.changed.delete(input.name);
  edit.changed.set(input.name, typing);
  return Object.assign(edit, { input, at: typing });
}

function changedIn(form) {
  return [...(edits.get(form)?.changed.keys() ?? [])].join(" ");
}

function liveLater(edit) {
  clearTimeout(edit.timer);
  if (leaves(edit.form)) return;
  // A box cleared to be typed in again is no mistake yet.
  edit.timer = setTimeout(async () => {
    const refused = await send(edit);
    if (!refused || refused.noted) return;
    const box = refusedBox(refused.id, edit);
    if (box?.value !== "") {
      refused.noted = true;
      note(refused.text, true);
    }
  }, 250);
}

const flushes = (form) => form.dataset.live === "bill_live" || form.dataset.flush !== undefined;

// A data-leave form goes when its box is left or Enter is pressed in it, not while it is typed
// in; a text Rust refused goes again.
const leaves = (form) => form.dataset.leave !== undefined;
async function leave(edit) {
  if (!edit?.changed.size) return;
  const again = edit.refused && !edit.queued && !edit.inflight;
  const refused = await (again ? live(edit) : send(edit));
  if (!refused) return;
  refused.noted = true;
  note(refused.text, true);
}

function onLeave({ target }) {
  if (target.form?.dataset?.leave === undefined) return;
  const { id } = target;
  // A box drawn again under the person's hands loses the focus only to get it back.
  setTimeout(() => {
    const box = document.getElementById(id);
    if (box?.form && box !== document.activeElement) leave(edits.get(box.form));
  });
}

// The box of a data-leave form whose text Rust refused is marked, also when it is drawn again.
function markRefused(edit) {
  if (edit.refused && leaves(edit.form)) {
    refusedBox(edit.refused.id, edit)?.setAttribute("aria-invalid", "true");
  }
}

function sendOne(edit) {
  clearTimeout(edit.timer);
  if (edit.queued) return edit.queued.promise;
  if (edit.inflight && edit.at <= edit.sent) return edit.inflight.promise;
  if (!edit.inflight && edit.refused && edit.at <= edit.sent) return Promise.resolve(edit.refused);
  return live(edit);
}

function send(edit) {
  clearTimeout(edit.timer);
  // Typing still waiting in another form goes first: this reply may draw that form again.
  sendEdits(edit.form);
  return sendOne(edit);
}

const onPage = (edit) => edits.get(edit.form) === edit && edit.form.isConnected !== false;

// Resolves to what Rust refused, if it did.
function live(edit) {
  const token = {};
  edit.queued = token;
  const pending = (async () => {
    let sent = 0;
    try {
      const html = await inTurn(() => {
        if (edit.queued === token) edit.queued = null;
        if (!onPage(edit) || !edit.changed.size) return null;
        sent = typing;
        edit.sent = sent;
        edit.inflight = token;
        const { live: command, payload } = edit.form.dataset;
        const values = { ...fields(edit.form), _changed: changedIn(edit.form) };
        return invoke(command, payload ? { [payload]: values } : values);
      });
      if (html === null || !onPage(edit)) return;
      took(edit, sent);
      const target = edit.at <= sent && document.getElementById(edit.form.dataset.target);
      if (!target) return;
      const parts = replaced(target, html);
      if (composing && parts.some(([old]) => old.contains(composing))) held.set(edit.form, edit.input);
      else drawParts(parts, html);
    } catch (error) {
      if (!onPage(edit) || edit.at > sent) return;
      const { id, text } = refusalOf(error);
      edit.refused = { edit, id, text };
      markRefused(edit);
      return edit.refused;
    } finally {
      if (edit.inflight === token) edit.inflight = null;
      if (edit.queued === token) edit.queued = null;
    }
  })();
  token.promise = pending;
  return pending;
}

// Rust took what the form held when `sent` edits had been made.
function took(edit, sent) {
  for (const [name, at] of edit.changed) if (at <= sent) edit.changed.delete(name);
  for (const [id, { at }] of unsent) {
    const box = document.getElementById(id);
    if (box?.dataset?.keep !== undefined) continue;
    if (at <= sent && (!box || liveForm(box) === edit.form)) unsent.delete(id);
  }
  if (edit.refused) {
    refusal?.remove?.();
    refusal = null;
  }
  edit.refused = false;
}

// Draws the parts of a live reply, keeping the focus and what is typed.
function drawParts(parts, html) {
  const focused = document.activeElement;
  const { id: focusId, value: text, selectionStart: start, selectionEnd: end } = focused ?? {};
  const searching = openSearch && openSearch.input === focused;
  const kept = [...unsent].filter(([id]) => parts.some(([old]) => old.contains?.(document.getElementById(id))));
  const keepPlaces = listPlaces();
  for (const [old, part] of parts) {
    if (part) old.replaceWith(part);
    else old.outerHTML = html;
  }
  keepPlaces();
  for (const [id, typed] of kept) {
    const box = document.getElementById(id);
    if (box) box.value = typed.text;
  }
  moveEdits();
  const again = focusId && document.getElementById(focusId);
  // Only a box that was replaced takes the focus back: focusing a date box again starts its
  // entry over at the first part.
  if (!again || again === focused) return;
  // The box being typed in keeps its text until it is left: "60.00" put back into a cleared rate
  // would turn a typed 14 into 1460.00.
  const shown = again.value;
  if (focusId === lastTyped && shown !== text) {
    again.value = text;
    again.addEventListener("blur", () => {
      if (again.value === text) again.value = shown;
    });
  }
  refocus(again);
  // A box entered with Tab is selected whole, so that typing replaces it.
  select(again, start, text && start === 0 && end === text.length ? again.value.length : end);
  if (searching) startSearch(again);
}

// Email, number and date boxes have no selection to put back (setSelectionRange throws).
function select(box, start, end) {
  const selects = !box.type || ["text", "search", "url", "tel", "password", "textarea"].includes(box.type);
  if (start != null && selects && box.setSelectionRange) box.setSelectionRange(start, end);
}

// A form drawn again takes over what is still waiting on the one it replaces.
function moveEdits() {
  for (const [form, edit] of [...edits]) {
    if (form.isConnected !== false) continue;
    edits.delete(form);
    const box = edit.changed.size && edit.input.id && document.getElementById(edit.input.id);
    const again = box && unsent.has(box.id) && liveForm(box);
    if (again) {
      edits.set(again, Object.assign(edit, { form: again, input: box }));
      markRefused(edit);
    } else clearTimeout(edit.timer);
  }
}

// What was typed after a page was asked for goes into the same box of the page that comes, when
// nothing else in the box's form differs: another row may stand in that place.
const otherFields = (box) => box?.form
  && JSON.stringify([box.form.dataset.product, { ...fields(box.form), [box.name]: null }]);
function typedSince(asked) {
  return [...unsent].filter(([, { at }]) => at > asked).map(([id, { text }]) => {
    const box = document.getElementById(id);
    const { selectionStart: start, selectionEnd: end } = box ?? {};
    return { id, text, start, end, others: otherFields(box), focused: box && box === document.activeElement };
  }).filter(({ others }) => others);
}

function putBack({ id, text, start, end, others, focused }) {
  const box = document.getElementById(id);
  if (!box || otherFields(box) !== others) return;
  box.value = text;
  if (focused && (!overlay?.classList.contains("show") || overlay?.contains?.(box))) {
    refocus(box);
    select(box, start, end);
    if (box.dataset?.search) startSearch(box);
  }
  typedIn(box);
  const form = liveForm(box);
  if (liveBox(box, form)) liveLater(edited(form, box));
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
  if (document.activeElement === option) refocus(search.input);
  collapseSearch();
  const hidden = [];
  for (const [name, value] of new URLSearchParams(option.dataset.fill)) {
    const box = form.elements.namedItem(name);
    if (box) {
      box.value = value;
      unsent.delete(box.id);
    }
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

function liveBox(input, form) {
  if (!form || input.dataset?.keep !== undefined) return false;
  if (!input.dataset?.search) return true;
  // A name typed in New Bill's header updates the bill as well. A search box in a form
  // without data-flush, or inside the fragment its form draws (Edit Bill), sends nothing more.
  const drawn = document.getElementById(form.dataset.target);
  return form.dataset.flush !== undefined && !drawn?.contains?.(input);
}

function onInput(event) {
  markGuarded(event);
  const input = event.target;
  if (input.dataset?.upper !== undefined && !event.isComposing) upper(input);
  typedIn(input);
  const form = liveForm(input);
  if (input.dataset.search) {
    dropPick(input);
    startSearch(input, { delay: 150 });
  }
  if (liveBox(input, form)) liveLater(edited(form, input));
}

// An action first sends what is typed and Rust has not taken (New Bill's lines, and any form marked
// data-flush), or Save would keep the old values. The form being submitted sends its own fields.
function waitingEdits(source) {
  const waiting = [];
  for (const edit of edits.values()) {
    if (edit.form === source) clearTimeout(edit.timer);
    else if (edit.changed.size && flushes(edit.form)) waiting.push(edit);
  }
  return waiting;
}

function sendEdits(source) {
  return Promise.all(waitingEdits(source).map(sendOne));
}

// A data-set button fills named fields of its form with the values Rust rendered (a query
// string) and sends that form's live update at once. The field data-enter names is typed in next.
function setFields(button) {
  const form = button.form ?? button.closest("form");
  if (!form) return;
  const refused = edits.get(form);
  if (refused?.refused) {
    focusBox(refusedBox(refused.refused.id, refused));
    return note(refused.refused.text, true);
  }
  let first = null;
  for (const [name, value] of new URLSearchParams(button.dataset.set)) {
    const box = form.elements.namedItem(name);
    if (!box) continue;
    box.value = value;
    first = first || box;
  }
  if (button.dataset.enter) focusBox(form.elements.namedItem(button.dataset.enter));
  if (!first || !form.dataset.live) return;
  return liveNow(form, first);
}

// The form's live update at once, in place of any still waiting for the typing pause.
async function liveNow(form, box) {
  typedIn(box);
  const refused = await send(edited(form, box));
  if (refused) note(refused.text, true);
}

function dismissOutside(target) {
  if (openSearch && !openSearch.box.contains(target)) collapseSearch();
}

function onFocusOut(event) {
  if (openSearch?.box.contains(event.target)) dismissOutside(event.relatedTarget);
  onLeave(event);
}

function onSearchKey(event) {
  if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
  const box = event.target.closest(".autobox");
  if (!box) return;
  const search = openSearch?.box === box ? openSearch : null;
  if ((event.key === "Escape" || event.key === "Tab") && search) {
    if (event.key === "Escape") {
      event.preventDefault();
      if (search.list.contains(event.target)) refocus(search.input);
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
  if (event.target !== input) refocus(input);
  if (!search?.list.children.length || search.query !== input.value) {
    return startSearch(input, { direction });
  }
  const last = search.list.children.length - 1;
  const next = search.active < 0 ? (direction > 0 ? 0 : last) : search.active + direction;
  highlight(search, Math.min(last, Math.max(0, next)));
}

// Esc and the dimmed backdrop close a dialog as its × does (the HTML's dismissModal), once any
// open suggestion list has closed. A guarded dialog with something typed asks first; dialogs
// that decide on the server mark their control with data-dismiss. On the question, they keep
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
  if (leaves(event.target)) leave(edits.get(event.target));
  else act(event.target, event.submitter);
}

// While the amounts are hidden, a tap on one shows that one and the next tap hides it again
// (HTML L1505); caught before the card or link it stands in, which do not open. A page drawn
// again has them all hidden.
document.addEventListener("click", (event) => {
  if (!document.body?.classList?.contains("privon")) return;
  const amount = event.target.closest?.(".priv");
  if (!amount) return;
  event.stopPropagation();
  event.preventDefault();
  amount.classList.toggle("reveal");
}, true);

const app = document.getElementById("app");
app.addEventListener("click", onClick);
app.addEventListener("pointerdown", (event) => dismissOutside(event.target));
app.addEventListener("mousedown", (event) => {
  if (event.target.closest("button[data-fill],button[data-search-open]")) event.preventDefault();
});
app.addEventListener("focusout", onFocusOut);
// The HTML's rate and quantity boxes select what they hold when entered (L3718).
app.addEventListener("focusin", ({ target: box }) => {
  if (box.dataset?.select !== undefined) box.select?.();
  if (box.dataset?.search && !putting && openSearch?.input !== box) startSearch(box);
});
document.addEventListener("compositionstart", (event) => {
  const mode = event.target.getAttribute?.("inputmode");
  composing = mode === "decimal" || mode === "numeric" ? null : event.target;
});
document.addEventListener("compositionend", (event) => {
  const box = event.target;
  composing = null;
  const form = liveForm(box);
  if (box.dataset?.upper !== undefined && upper(box)) {
    typedIn(box);
    if (form && !held.has(form)) held.set(form, box);
  }
  const waiting = [...held];
  held.clear();
  for (const [heldForm, input] of waiting) if (heldForm.isConnected) liveNow(heldForm, input);
});
// On document, as the HTML (L1599): opening a dialog removes the button that was pressed, and
// the focus falls to the body.
document.addEventListener("keydown", onKey);
// Re-sync 3s after returning to the app and at once when the device comes online (HTML L9806-9811).
document.addEventListener("visibilitychange", () => {
  if (visTimer != null) clearTimeout(visTimer);
  visTimer = null;
  if (!document.hidden && syncCmd) {
    visTimer = setTimeout(() => {
      visTimer = null;
      if (!document.hidden) syncNow();
    }, 3000);
  }
});
window.addEventListener?.("online", () => {
  if (syncCmd) syncNow();
});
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
).then((shown) => {
  if (shown && syncCmd) syncNow();
});
