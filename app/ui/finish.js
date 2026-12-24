"use strict";
// The last screen: what's better now, the emergency card, undo, and removing the app.
function plainList(texts) {
  const list = el("ul", "plain");
  texts.forEach((t) => list.append(el("li", "", t)));
  return list;
}

// Also shown when the app is opened again later, so there's always a way back.
function undoGroup(on) {
  return group("Switched on by this app", "Undo everything puts these back as they were. It doesn't turn the firewall off, or change your passwords and accounts.",
    plainList(on), plainButton("Undo everything", undoEverything));
}

async function undoEverything() {
  working("Undoing everything", PERMISSION);
  let problem = "";
  try { await call("undo_everything"); } catch (e) { problem = String(e); }
  await home();
  say(problem || "Everything this app switched on is back as it was. Some of it needs a restart.");
}

async function openFinish() {
  working("Checking once more", "This takes about 15 seconds at most. Nothing is being changed.");
  let now, on = [], unread = "";
  try { now = await call("quick_check"); } catch (e) { home(); return say("Reason: " + e); }
  try { on = await call("switched_on"); } catch (e) { unread = String(e); }
  last = now;
  const before = new Map((first || []).map((f) => [f.id, f.status]));
  const fixed = now.filter((f) => f.status === "good" && before.get(f.id) === "attention");
  const todo = now.filter((f) => f.status === "attention"), unsure = now.filter((f) => f.status === "unknown");
  const parts = [];
  if (fixed.length) parts.push(section("Better than when you started", fixed));
  const made = el("p", "reason");
  made.setAttribute("role", "status");
  parts.push(group("Make your emergency card", "One page that says what to do if someone calls about your computer, or you click something bad. Print it, fill in two lines by hand, and keep it by the computer.",
    plainButton("Make the card", async () => {
      try { made.textContent = "It's on your desktop, called " + await call("card_make") + ". It should have opened, so you can print it."; } catch (e) { made.textContent = String(e); }
    }), made));
  if (todo.length) parts.push(group("Still to sort out", "Go back for these now, or another day.", plainList(todo.map((f) => f.title))));
  if (unsure.length) parts.push(group("We couldn't check", "", plainList(unsure.map((f) => f.title))));
  if (unread) parts.push(group("We couldn't read what this app changed", "Reason: " + unread));
  if (on.length) parts.push(undoGroup(on));
  next("Remove this app", drawRemove);
  draw(fixed.length ? n(fixed.length, "thing is", "things are") + " better now" : "Finishing up",
    todo.length ? n(todo.length, "thing is", "things are") + " still open. You can finish anyway." : "We found nothing left to sort out in what we could check.",
    home, ["next", "back", "close"], ...parts);
}

async function drawRemove() {
  say("");
  const deletes = await call("can_remove").catch(() => false);
  next("Remove it now", async () => {
    $("next").disabled = true;
    try { await call("remove_app"); } catch (e) { $("next").disabled = false; say(String(e)); }
  });
  draw("Remove Cyber Clutter Cleaner?", deletes
    ? "The app closes, then deletes itself. Your protection stays on without it."
    : "The app closes and clears its temporary files. It isn't on this computer's own drive, so that copy stays where it is.",
    openFinish, ["next", "back", "close"],
    group("What stays", "", plainList([
      "Firefox, Bitwarden, and the settings you switched on",
      "Your to-do list and emergency card, if you made them",
      "A small note inside Windows of what was changed, so a fresh copy of this app can undo it",
    ])));
}
