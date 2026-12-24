"use strict";
// The first screen, and the list of steps after the check.
const MENU = [
  ["firefox", "Set up Firefox", "Blocks ads and known scam sites.", () => openFirefox()],
  ["passwords", "Set up Bitwarden", "Remembers your passwords, and brings over the ones you have.", () => openBitwarden()],
  ["accounts", "Protect your big accounts", "Your email first, then your bank.", () => openAccounts()],
  ["computer", "Protect this computer", "Finds things that don't belong, and turns down tracking.", () => openComputer()],
  ["finish", "Finish", "Print an emergency card, then remove this app.", () => openFinish()],
];

function menu() {
  const list = el("ol", "menu");
  for (const [id, title, about, open] of MENU) {
    const li = el("li"), b = el("button", "go");
    b.type = "button";
    b.setAttribute("aria-label", title + (done.has(id) ? ", done" : ""));
    b.onclick = () => { say(""); open(); };
    const words = el("span", "words");
    words.append(el("strong", "", title), el("span", "", about));
    b.append(el("span", done.has(id) ? "number done" : "number", done.has(id) ? "✓" : String(list.children.length + 1)), words);
    li.append(b);
    list.append(li);
  }
  return group("What to do, in order", "You can stop after any step and come back later.", list);
}

async function home() {
  say("");
  $("results").onchange = null;
  buttons("check", ...(last.length ? ["copy"] : []), "close");
  $("check").className = last.length ? "quiet" : "primary";
  if (last.length) show(last);
  else {
    $("headline").textContent = "Let's look at how safe this computer is";
    $("summary").textContent = "This takes about 15 seconds. It only looks. It won't change anything or send your results anywhere.";
    $("counts").hidden = true;
    showLooking(false);
  }
  $("headline").focus();
  // Someone who opens the app again later may only want to undo things.
  if (!last.length) {
    const on = await call("switched_on").catch(() => []);
    if (on.length && !last.length && !$("check").hidden) $("results").append(undoGroup(on));
  }
}
home();
