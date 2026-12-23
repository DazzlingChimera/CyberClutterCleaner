"use strict";
// The Firefox screen: choose what to add, see what's on, and undo it.
const BUTTONS = ["check", "firefox", "passwords", "apply", "next", "copy", "back", "close"];
let goBack = home;

function buttons(...shown) {
  for (const id of BUTTONS) $(id).hidden = !shown.includes(id);
}

// Show the way in once there's something to do there.
async function offerFirefox(checked) {
  const setup = await call("firefox_setup").catch(() => null);
  const ours = setup && setup.offers.some((o) => o.state === "ours");
  if (!checked && !ours) return;
  $("firefox").textContent = ours ? "Firefox setup and undo" : "Set up Firefox";
  $("firefox").hidden = false;
  if (ours) $("passwords").hidden = false;
  $("firefox").className = checked && !ours ? "primary" : "quiet";
  $("check").className = checked && !ours ? "quiet" : "primary";
}

function choice(o, ticked) {
  const label = el("label", "choice");
  const box = el("input");
  box.type = "checkbox";
  box.value = o.item;
  box.checked = ticked;
  const words = el("span", "words");
  words.append(el("strong", "", o.title), el("span", "", o.why));
  if (o.note) words.append(el("span", "reason", o.note));
  label.append(box, words);
  return label;
}

function group(title, about, ...parts) {
  const s = el("section");
  s.append(el("h2", "", title));
  if (about) s.append(el("p", "about", about));
  s.append(...parts);
  return s;
}
const ticked = (id) => [...document.querySelectorAll("#" + id + " input:checked")].map((b) => b.value);

function drawFirefox(setup, headline, summary, showNext) {
  const by = (...s) => setup.offers.filter((o) => s.includes(o.state));
  const usable = setup.firefox === "ready" || setup.firefox === "missing";
  const ready = usable ? by("ready") : [], ours = by("ours"), rest = by("already", "managed", "unknown");
  const parts = [];

  if (showNext) parts.push(group("What to do next", "", stepList(setup.next)));
  if (setup.problem) parts.push(group("Not yet", setup.problem));
  if (ready.length) {
    const box = el("div");
    box.id = "ready";
    box.append(...ready.map((o) => choice(o, o.ticked && !showNext)));
    parts.push(group(ours.length ? "You can also add" : "Choose what to add",
      "These apply to everyone who uses Firefox on this computer. You can undo them later.", box));
  }
  if (ours.length) {
    const box = el("div");
    box.id = "ours";
    box.append(...ours.map((o) => choice(o, true)));
    const undo = el("button", "open", "Undo the ticked ones");
    undo.type = "button";
    undo.id = "undo";
    undo.onclick = () => change(false, ticked("ours"));
    parts.push(group("Switched on by this app",
      "Undoing puts Firefox's settings back as they were. Add-ons are removed along with their own settings, but not your Bitwarden account. Firefox and your bookmarks stay.", box, undo));
  }
  if (rest.length) {
    const list = el("div");
    for (const o of rest) {
      const row = el("div", "finding"), body = el("div");
      body.append(el("h3", "", o.title), el("p", "", o.note));
      row.append(mark(o.state === "unknown" ? "unknown" : "good"), body);
      list.append(row);
    }
    parts.push(group("Left as it is", "", list));
  }

  $("headline").textContent = headline || (ours.length ? "Your Firefox setup" : "Make Firefox safer");
  $("summary").textContent = summary || (setup.firefox === "missing"
    ? "Firefox blocks more ads and scams than Chrome or Edge. We'll get it from Mozilla and add the parts you tick. Your current browser stays."
    : "Untick anything you don't want. Nothing changes until you press the button.");
  $("apply").textContent = setup.firefox === "missing" ? "Install and set up Firefox" : ours.length ? "Add the ticked ones" : "Set up Firefox";
  $("results").replaceChildren(...parts);
  $("results").scrollTop = 0;
  buttons(...(ready.length ? ["apply"] : []), ...(showNext ? ["passwords"] : []), "back", "close");
  const count = () => { $("apply").disabled = !ticked("ready").length; };
  $("results").onchange = count;
  count();
  $("headline").focus();
}

async function openFirefox(headline, summary, showNext) {
  goBack = home;
  $("counts").hidden = true;
  try {
    drawFirefox(await call("firefox_setup"), headline, summary, showNext);
  } catch (e) {
    $("headline").textContent = "We couldn't look at Firefox";
    $("summary").textContent = "Nothing has been changed.";
    $("results").replaceChildren();
    buttons("back", "close");
    say("Reason: " + e);
  }
}

async function change(on, items) {
  if (!items.length) return say("Tick at least one first.");
  say("");
  buttons();
  $("headline").textContent = on ? "Setting up Firefox" : "Undoing";
  $("summary").textContent = "Windows will ask if you want to allow this. Check that it names Cyber Clutter Cleaner, then choose Yes. It says the publisher is unknown because this is a homemade app."
    + (on ? " If Firefox has to be downloaded, this can take a few minutes." : "");
  $("results").replaceChildren(group("Working on it", "Please leave this window open.", el("div", "bar")));
  let problem = "";
  try { await call("firefox_change", { on, items }); } catch (e) { problem = String(e); }
  if (problem) await openFirefox("That didn't fully work", problem, false);
  else if (on) await openFirefox("Firefox is set up", "A few things are left for you to do. Go through the list from the top.", true);
  else await openFirefox("Undone", "Firefox's earlier settings are back. They take effect the next time Firefox opens.", false);
}

$("firefox").onclick = () => { say(""); openFirefox(); };
$("apply").onclick = () => change(true, ticked("ready"));
$("back").onclick = () => goBack();
function home() {
  say("");
  $("results").onchange = null;
  $("firefox").hidden = false;
  if (last.length) { buttons("check", "firefox", "passwords", "copy", "close"); show(last); }
  else { buttons("check", "firefox", "close"); start(); }
  offerFirefox(last.length > 0);
  $("headline").focus();
}
start();
offerFirefox(false);
