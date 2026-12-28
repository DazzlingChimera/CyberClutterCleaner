"use strict";
// Step 7: what's better now, the emergency card, and removing the app. Undo lives here too.
// Shown when the app is opened again later as well, so there's always a way back.
function undoFold(on) {
  return fold("Undo what this app switched on", el("p", "soft", "This puts everything below back as it was. It doesn't turn the firewall off, bring back removed browsers, or change your passwords and accounts."),
    bullets(on), button("Undo everything", undoEverything));
}

async function undoEverything() {
  working("Undoing everything", PERMISSION);
  let problem = "";
  try { await call("undo_everything"); } catch (e) { problem = String(e); }
  if (!problem) { done.clear(); remember(); }
  part = null;
  progress(0);
  show({ title: problem ? "That didn't fully work" : "Everything is undone", text: problem || "What this app switched on is back as it was. Some of it needs a restart.",
    yes: "All steps", go: allParts, other: ["Remove this app", () => removeApp(allParts)] });
}

async function openFinish() {
  working("Checking once more", "This takes about 15 seconds at most. Nothing is being changed.");
  try { found = await call("quick_check"); } catch (e) {
    return show({ title: "The last check couldn't finish", text: "You can carry on without it.", yes: "Next", go: () => card(openFinish), say: "Reason: " + e });
  }
  const before = new Map((first || []).map((f) => [f.id, f.status]));
  const fixed = found.filter((f) => f.status === "good" && before.get(f.id) === "attention"), todo = found.filter((f) => f.status === "attention");
  const list = [];
  if (fixed.length) list.push({ title: n(fixed.length, "thing is", "things are") + " better now", body: [bullets(fixed.map((f) => f.title))] });
  list.push(todo.length ? { title: n(todo.length, "thing is", "things are") + " still open", text: "Go back for these now, or another day. You can finish anyway.", body: [bullets(todo.map((f) => f.title)), everything()], other: ["Go back", allParts] }
    : { title: "Nothing left to sort out", text: "That's true for everything we could check.", body: [everything()] });
  const options = { span: [0, .5], after: () => card(() => last(list, options)) };
  walk(list, options);
}

function card(before) {
  progress(.6);
  const onward = () => removeApp(() => card(before));
  show({ title: "Make your emergency card", text: "One page that says what to do if someone calls about your computer, or you click something bad.", back: before, yes: "Make the card", other: ["Skip this", onward],
    go: async () => {
      $("next").disabled = true;
      let name;
      try { name = await call("card_make"); } catch (e) { $("next").disabled = false; return say(String(e)); }
      show({ title: "Print your card", text: "It's on your desktop, called " + name + ", and should have opened. Print it, fill in the two lines by hand, and keep it by the computer.", back: () => card(before), go: onward });
    } });
}

async function removeApp(back) {
  const deletes = await call("can_remove").catch(() => false);
  if (part) progress(.9);
  show({ title: "Remove Cyber Clutter Cleaner?", back, text: deletes ? "You don't need it any more. The app closes, then deletes itself. Your protection stays on without it."
    : "The app closes and clears its temporary files. It isn't on this computer's own drive, so that copy stays where it is.",
    body: [fold("What stays", bullets(["Firefox, your password manager, and the settings you switched on", "Your to-do list and emergency card, if you made them",
      "A small note inside Windows of what was changed, so a fresh copy of this app can undo it"]))],
    yes: "Remove it now", other: ["Keep it for now", close], go: async () => {
      $("next").disabled = true;
      try { await call("remove_app"); } catch (e) { $("next").disabled = false; say(String(e)); }
    } });
}
