"use strict";
// The first screen, the check, and the list of all steps for anyone who wants to jump.
let found = [], first = null;

function mark(status) {
  const m = el("span", "mark " + status, SYMBOL[status]);
  m.setAttribute("aria-hidden", "true");
  return m;
}
const WORDS = { attention: "To sort out", unknown: "Couldn't check", good: "Good" };
function results(findings) {
  const list = el("ul", "results"), order = Object.keys(WORDS);
  for (const f of [...findings].sort((a, b) => order.indexOf(a.status) - order.indexOf(b.status))) {
    const li = el("li"), words = el("span", "", f.title + (f.items.length ? " (" + f.items.join(", ") + ")" : ""));
    if (f.detail) words.append(el("span", "soft", "Reason: " + f.detail));
    li.append(mark(f.status), words);
    list.append(li);
  }
  return list;
}
function asText(findings) {
  return findings.map((f) => WORDS[f.status] + ": " + f.title
    + (f.items.length ? " [" + f.items.join(", ") + "]" : "") + (f.detail ? " (" + f.detail + ")" : "")).join("\r\n");
}
const everything = () => fold("See everything we checked", results(found), button("Copy results", () =>
  navigator.clipboard.writeText(asText(found)).then(() => say("Copied. You can paste it into a message."), () => say("Copying didn't work. Try again."))));

async function home() {
  part = null;
  progress(0);
  const again = done.size > 0, undo = el("div");
  show({ title: again ? "Welcome back" : "Let's make this computer safer",
    text: again ? "We'll take a quick look first, then carry on where you stopped."
      : "First we take a quick look, which changes nothing. Then we go through what's worth doing, one thing at a time.",
    yes: again ? "Carry on" : "Start", go: check, body: [undo] });
  // Someone who opens the app again later may only want to undo things.
  const on = await call("switched_on").catch(() => []);
  if (on.length) undo.append(undoFold(on));
}

async function check() {
  part = null;
  progress(0);
  working("Having a look", "This takes about 15 seconds at most. Nothing is being changed, and nothing is sent anywhere.");
  try {
    found = await call("quick_check");
    first ??= found;
  } catch (e) {
    return show({ title: "The check couldn't finish", text: "Nothing has been changed. Close other programs, then try again.", yes: "Try again", go: check, say: "Reason: " + e });
  }
  started = true;
  const todo = found.filter((f) => f.status === "attention").length, next = nextPart();
  show({ title: todo ? n(todo, "thing", "things") + " to sort out" : "Nothing urgent here",
    text: (todo ? "Don't worry about the list. We'll go one small step at a time" : "A few steps still help you stay safe. We'll go through them one at a time")
      + ", starting with \"" + next.title + "\".",
    yes: "Let's go", go: () => openPart(next.id), body: [everything()] });
}

async function allParts() {
  part = null;
  progress(0);
  const list = el("ol", "menu");
  PARTS.forEach((p, i) => {
    const li = el("li"), b = el("button", "go"), words = el("span", "words"), is = done.has(p.id);
    b.type = "button";
    b.setAttribute("aria-label", p.title + (is ? ", done" : ""));
    b.onclick = () => openPart(p.id);
    words.append(el("strong", "", p.title), el("span", "soft", p.about));
    b.append(el("span", is ? "number done" : "number", is ? "✓" : String(i + 1)), words);
    li.append(b);
    list.append(li);
  });
  show({ title: "All steps", text: "They work best in this order, but you can open any of them.", body: [list, everything()] });
  const on = await call("switched_on").catch(() => []);
  if (on.length && list.isConnected) $("body").append(undoFold(on));
}
home();
