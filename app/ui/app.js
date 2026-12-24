"use strict";
const call = window.__TAURI__.core.invoke;
const $ = (id) => document.getElementById(id);
let last = [], first = null;

const LOOKING_AT = [
  "Which browser you use, and its add-ons",
  "Whether you have a password manager",
  "Windows version and updates",
  "Virus protection and firewall",
  "Whether your files are encrypted",
  "Remote-control programs",
];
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
  location: "Open Location",
  activityhistory: "Open Activity history",
  clipboard: "Open Clipboard",
};
const SYMBOL = { attention: "!", unknown: "?", good: "✓" };

// Text always goes in as text, because add-on names come from other people.
function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text) e.textContent = text;
  return e;
}
function mark(status) {
  const m = el("span", "mark " + status, SYMBOL[status]);
  m.setAttribute("aria-hidden", "true");
  return m;
}
const things = (n) => (n === 1 ? "1 thing" : n + " things");

// The steps stay on screen after a button opens another window, so people can follow along.
function stepList(steps) {
  const list = el(steps.length > 1 ? "ol" : "ul", "steps");
  for (const s of steps) {
    const li = el("li", "", s.text);
    if (s.page) {
      const b = el("button", "open", PAGE_BUTTONS[s.page]);
      b.type = "button";
      const after = el("p", "reason");
      after.setAttribute("role", "status");
      b.onclick = () => call("open_page", { page: s.page }).then(
        () => { after.textContent = "Opened in another window. Come back here for the next step."; },
        (e) => { after.textContent = String(e); });
      li.append(b, after);
    }
    list.append(li);
  }
  return list;
}

function howTo(f) {
  const steps = el("div");
  steps.id = "steps-" + f.id;
  steps.hidden = true;
  steps.append(stepList(f.steps));
  const toggle = el("button", "how", "Show me how");
  toggle.type = "button";
  toggle.setAttribute("aria-expanded", "false");
  toggle.setAttribute("aria-controls", steps.id);
  toggle.setAttribute("aria-label", "Show me how: " + f.title);
  toggle.onclick = () => {
    steps.hidden = !steps.hidden;
    toggle.textContent = steps.hidden ? "Show me how" : "Hide the steps";
    toggle.setAttribute("aria-label", toggle.textContent + ": " + f.title);
    toggle.setAttribute("aria-expanded", String(!steps.hidden));
  };
  return [toggle, steps];
}

function row(f) {
  const box = el("div", "finding");
  const body = el("div");
  body.append(el("h3", "", f.title));
  if (f.status !== "good") {
    body.append(el("p", "", f.why));
    if (f.items.length) {
      const list = el("ul");
      f.items.forEach((i) => list.append(el("li", "", i)));
      body.append(list);
    }
    if (f.if_skipped) body.append(el("p", "skip", f.if_skipped));
    if (f.detail) body.append(el("p", "reason", "Reason: " + f.detail));
    if (f.steps.length) body.append(...howTo(f));
  }
  box.append(mark(f.status), body);
  return box;
}

function section(title, findings) {
  const s = el("section");
  s.append(el("h2", "", title), ...findings.map(row));
  return s;
}

function say(text) { $("notice").textContent = text; }

function show(findings) {
  last = findings;
  const by = (s) => findings.filter((f) => f.status === s);
  const todo = by("attention"), unsure = by("unknown"), good = by("good");

  $("headline").textContent = todo.length ? things(todo.length) + " to sort out"
    : unsure.length ? "Nothing to fix in what we could check" : "Everything we checked looks good";
  $("summary").textContent = todo.length
    ? "Work through the steps on the right, in order. They sort out most of these."
    : "The steps on the right still help you stay safe.";
  $("counts").replaceChildren(...[
    ["attention", todo.length, "to sort out"], ["unknown", unsure.length, "we couldn't check"], ["good", good.length, "already good"],
  ].filter((c) => c[1]).map(([s, n, words]) => {
    const li = el("li");
    li.append(mark(s), el("span", "", n + " " + words));
    return li;
  }));
  $("counts").hidden = false;

  const parts = [menu()];
  if (todo.length) parts.push(section("To sort out, most important first", todo));
  if (unsure.length) parts.push(section("We couldn't check", unsure));
  if (good.length) {
    const s = el("section"), d = el("details", "good-list");
    d.open = !todo.length;
    d.append(el("summary", "", "Already good (" + good.length + ")"), ...good.map(row));
    s.append(d);
    parts.push(s);
  }
  $("results").replaceChildren(...parts);
  $("results").scrollTop = 0;
}

function showLooking(running) {
  const s = el("section");
  s.append(el("h2", "", running ? "Looking at" : "What we'll look at"));
  if (running) s.append(el("div", "bar"));
  const list = el("ul", "looking");
  LOOKING_AT.forEach((t) => list.append(el("li", "", t)));
  s.append(list);
  $("results").replaceChildren(s);
}

async function check() {
  $("check").disabled = true;
  buttons("check");
  $("counts").hidden = true;
  $("headline").textContent = "Checking this computer";
  $("summary").textContent = "This takes about 15 seconds at most. Nothing is being changed.";
  say("");
  showLooking(true);
  try {
    const found = await call("quick_check");
    first ??= found;
    show(found);
    buttons("check", "copy", "close");
    $("check").className = "quiet";
  } catch (e) {
    $("headline").textContent = "The check couldn't finish";
    $("summary").textContent = "Nothing has been changed. Close other programs, then check again.";
    say("Reason: " + e);
    $("results").replaceChildren();
    buttons("check", "close");
  }
  $("check").textContent = "Check again";
  $("check").disabled = false;
  $("headline").focus();
}

function asText() {
  const words = { attention: "To sort out", unknown: "Couldn't check", good: "Good" };
  return last.map((f) => words[f.status] + ": " + f.title
    + (f.items.length ? " [" + f.items.join(", ") + "]" : "") + (f.detail ? " (" + f.detail + ")" : "")).join("\r\n");
}

$("check").onclick = check;
$("close").onclick = async () => { if (await call("close")) fileStillHere(); };
$("copy").onclick = () => navigator.clipboard.writeText(asText()).then(
  () => say("Copied. You can paste it into a message."), () => say("Copying didn't work. Try again."));

