"use strict";
const call = window.__TAURI__.core.invoke;
const $ = (id) => document.getElementById(id);
let last = [];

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
  encryption: "Open encryption settings",
  programs: "Open installed apps",
  browsers: "Open default apps",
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
    if (f.page) {
      const b = el("button", "open", PAGE_BUTTONS[f.page]);
      b.type = "button";
      b.onclick = () => call("open_page", { page: f.page }).then(() => say(""), (e) => say(String(e)));
      body.append(b);
    }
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
    ? "Nothing has been changed. This version only looks, so any fixing is up to you for now."
    : "Nothing has been changed.";
  $("counts").replaceChildren(...[
    ["attention", todo.length, "to sort out"], ["unknown", unsure.length, "we couldn't check"], ["good", good.length, "already good"],
  ].filter((c) => c[1]).map(([s, n, words]) => {
    const li = el("li");
    li.append(mark(s), el("span", "", n + " " + words));
    return li;
  }));
  $("counts").hidden = false;

  const parts = [];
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
  $("copy").hidden = $("counts").hidden = true;
  $("headline").textContent = "Checking this computer";
  $("summary").textContent = "This takes about 15 seconds at most. Nothing is being changed.";
  say("");
  showLooking(true);
  try {
    show(await call("quick_check"));
    $("copy").hidden = false;
  } catch (e) {
    $("headline").textContent = "The check couldn't finish";
    $("summary").textContent = "Nothing has been changed. Close other programs, then check again.";
    say("Reason: " + e);
    $("results").replaceChildren();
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
$("close").onclick = () => call("close");
$("copy").onclick = () => navigator.clipboard.writeText(asText()).then(
  () => say("Copied. You can paste it into a message."), () => say("Copying didn't work. Try again."));
showLooking(false);
