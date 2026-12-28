"use strict";
// Draws one screen at a time. Every screen has one thing to read, one thing to do and one yellow button.
const call = window.__TAURI__.core.invoke;
const $ = (id) => document.getElementById(id);

const PAGE_BUTTONS = {
  updates: "Open Windows Update",
  security: "Open Windows Security",
  privacy: "Open Privacy & security",
  bitlocker: "Open BitLocker",
  prompts: "Open message settings",
  programs: "Open installed apps",
  browsers: "Open Default apps",
  recoverykeys: "Open recovery keys",
  windowsdownload: "Open Microsoft's download page",
  firefoxdownload: "Open Firefox's site",
  bitwarden: "Open Bitwarden's site",
  firefox: "Open Firefox",
  firefoximport: "Open Firefox's import",
  blockedtest: "Try a blocked address",
  bitwardensignup: "Open Bitwarden's sign-up page",
  bitwardentwostep: "Open two-step login",
  bitwardenimport: "Open Bitwarden's import page",
  bitwardendownload: "Open Bitwarden's download page",
  chrome: "Open Chrome",
  edge: "Open Edge",
  firefoxpasswords: "Open Firefox's passwords",
  onedrivesite: "Open OneDrive online",
  googledevices: "Open your Google devices",
  googlephone: "Open recovery phone",
  googleemail: "Open recovery email",
  gmailforwarding: "Open Gmail forwarding",
  gmailfilters: "Open Gmail filters",
  googleapps: "Open connected apps",
  googlepassword: "Open Google password",
  googletwostep: "Open Google's 2-Step Verification",
  microsoftactivity: "Open Microsoft security",
  microsoftdevices: "Open your Microsoft devices",
  microsoftsignin: "Open how you sign in",
  outlookforwarding: "Open Outlook forwarding",
  outlookrules: "Open Outlook rules",
  microsoftapps: "Open connected apps",
  microsoftpassword: "Open Microsoft password",
  apple: "Open Apple's account page",
  gmailwelcome: "Open the search in Gmail",
  googlelinked: "Open linked apps",
  outlookmail: "Open Outlook",
  location: "Open Location",
  taskbar: "Open Taskbar settings",
  clipboard: "Open Clipboard",
};
const SYMBOL = { attention: "!", unknown: "?", good: "✓" };
const PERMISSION = "Windows will ask if you want to allow this. Check that it names Cyber Clutter Cleaner, then choose Yes. It says the publisher is unknown because this is a homemade app.";

// Text always goes in as text, because add-on names come from other people.
function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text) e.textContent = text;
  return e;
}
const n = (count, one, many) => count + " " + (count === 1 ? one : many);
function say(text) { $("notice").textContent = text; }

function button(text, work) {
  const b = el("button", "open", text);
  b.type = "button";
  b.onclick = work;
  return b;
}
function bullets(texts) {
  const list = el("ul", "points");
  texts.forEach((t) => list.append(el("li", "", t)));
  return list;
}
function fold(title, ...parts) {
  const d = el("details");
  d.append(el("summary", "", title), ...parts);
  return d;
}
function choice(o, ticked) {
  const label = el("label", "choice"), box = el("input"), words = el("span", "words");
  box.type = "checkbox";
  box.value = o.item;
  box.checked = ticked;
  words.append(el("strong", "", o.title));
  if (o.why) words.append(el("span", "", o.why));
  if (o.note) words.append(el("span", "soft", o.note));
  label.append(box, words);
  return label;
}
function boxes(id, offers, on) {
  const box = el("div");
  box.id = id;
  box.append(...offers.map((o) => choice(o, on ?? o.ticked)));
  return box;
}
const ticked = (id) => [...document.querySelectorAll("#" + id + " input:checked")].map((b) => b.value);

// Opens one of the app's listed pages. The yellow button is this one first, and Next once it's been pressed.
const pageButton = (page) => opener({ text: PAGE_BUTTONS[page], work: () => call("open_page", { page }) });
function opener({ text, work }) {
  const b = button(text, () => {
    b.disabled = true;
    work().then(() => {
      if (!b.isConnected) return;
      say("Opened in another window. Come back here when you're done.");
      b.classList.remove("first");
      $("next").className = "primary";
    }, (e) => { if (b.isConnected) say(String(e)); }).finally(() => { b.disabled = false; });
  });
  b.classList.add("first");
  return b;
}

/* One screen:
   title, text   what to do, in a few words and then a few sentences
   page          a page to open for it
   opens         or something else to open, as { text, work }
   body          anything else to show
   yes, go       the yellow button and what it does
   other         [text, work] for a second answer, if there is one
   back          where Back goes */
function show(s) {
  say(s.say || "");
  $("headline").textContent = s.title;
  $("text").textContent = s.text || "";
  $("text").hidden = !s.text;
  $("body").onchange = null;
  const opens = s.page ? pageButton(s.page) : s.opens ? opener(s.opens) : null;
  $("body").replaceChildren(...(opens ? [opens] : []), ...(s.body || []));
  $("next").hidden = !s.go;
  $("next").textContent = s.yes || "Next";
  $("next").className = opens ? "plain-button" : "primary";
  $("next").disabled = false;
  $("next").onclick = s.go || null;
  $("other").hidden = !s.other;
  if (s.other) [$("other").textContent, $("other").onclick] = s.other;
  $("back").hidden = !s.back;
  $("back").onclick = s.back || null;
  $("parts").hidden = !started || !!s.busy;
  $("close").hidden = !!s.busy;
  document.querySelector("main").scrollTop = 0;
  $("headline").focus();
}

/* Goes through screens one by one. A screen's own `go`, `other` or `back` wins over the usual next and previous.
   `other` can be a function that is given the way onward. `span` is the share of the progress bar this list covers. */
function walk(list, { before, after, span = [0, 1], at = 0 }) {
  const s = list[at];
  const to = (i) => walk(list, { before, after, span, at: i });
  const onward = () => (at + 1 < list.length ? to(at + 1) : after());
  progress(span[0] + (span[1] - span[0]) * (at + 1) / (list.length + 1));
  show({ ...s, go: s.go ? () => s.go(onward) : onward, back: s.back || (at ? () => to(at - 1) : before),
    other: s.other && [s.other[0], () => s.other[1](onward, to)] });
}
const last = (list, options) => walk(list, { ...options, at: list.length - 1 });

function working(title, text) {
  show({ title, text, busy: true, body: [el("div", "wait")] });
}

// The steps, in order. Each file adds its own work.
let started = false, part = null;
const PARTS = [
  { id: "browser", title: "Firefox and your password manager", about: "A safer browser, with Bitwarden to look after your passwords.", open: () => openBrowser() },
  { id: "passwords", title: "Move your passwords", about: "Out of your old browser and into Bitwarden.", open: () => openPasswords() },
  { id: "closing", title: "Close accounts you don't use", about: "Fewer old accounts means fewer places to be hacked.", open: () => openClosing() },
  { id: "old", title: "Remove old browsers", about: "Chrome and others like it, once everything is moved.", open: () => openOld() },
  { id: "accounts", title: "Protect your big accounts", about: "Your email first, then your bank.", open: () => openAccounts() },
  { id: "computer", title: "Protect this computer", about: "Finds things that don't belong, and turns down tracking.", open: () => openComputer() },
  { id: "finish", title: "Finish", about: "Print an emergency card, then remove this app.", open: () => openFinish() },
];
// Kept with the window's temporary files, so someone can stop and come back another day.
const done = new Set((() => { try { return JSON.parse(localStorage.getItem("done")) || []; } catch { return []; } })());
// Whoever already has another password manager keeps it.
let manager = (() => { try { return localStorage.getItem("manager") || "Bitwarden"; } catch { return "Bitwarden"; } })();
function remember() { try { localStorage.setItem("done", JSON.stringify([...done])); localStorage.setItem("manager", manager); } catch { /* it only forgets */ } }

function progress(share) {
  const i = PARTS.findIndex((p) => p.id === part);
  $("part").textContent = i < 0 ? "Cyber Clutter Cleaner" : "Step " + (i + 1) + " of " + PARTS.length + ": " + PARTS[i].title;
  $("bar").hidden = i < 0;
  $("bar").value = share;
}
function openPart(id) {
  part = id;
  progress(0);
  PARTS.find((p) => p.id === id).open();
}
const nextPart = () => PARTS.find((p) => !done.has(p.id) && p.id !== "finish") || PARTS[PARTS.length - 1];

// A good place to stop, after every step.
function finishPart() {
  done.add(part);
  remember();
  progress(1);
  const next = nextPart();
  show({ title: "That step is done", text: "Next is \"" + next.title + "\". " + next.about + " You can also stop here and open this app again another day.",
    yes: "Carry on", go: () => openPart(next.id), other: ["Stop for today", close] });
}

async function close() { if (await call("close")) fileStillHere(); }
function fileStillHere() {
  say("The password file is still on this computer, and anyone could open it. Delete it first, or press Close again to leave it there.");
}
$("close").onclick = close;
$("parts").onclick = () => allParts();
