"use strict";
// Step 3: removing Chrome and other browsers built on it, one at a time, once nothing in them is needed.
async function openOld() {
  working("Looking for old browsers", "This takes a moment.");
  let list;
  try { list = await call("old_browsers"); } catch (e) {
    return show({ title: "We couldn't look for old browsers", text: "Nothing has been changed.", yes: "Try again", go: openOld, other: ["Skip this step", finishPart], say: "Reason: " + e });
  }
  if (!list.length) return show({ title: "No old browsers here", text: "We didn't find Chrome, Edge or another browser like them.", go: finishPart });
  const names = list.map((b) => b.name);
  show({ title: names.length === 1 ? names[0] + " is still here" : names.length + " other browsers are still here",
    text: "Each one is another place that keeps passwords and needs updates. Now that you have Firefox, you can remove " + (names.length === 1 ? "it." : "them, one at a time."),
    body: names.length > 1 ? [bullets(names)] : [], go: () => oneBrowser(list, 0), other: ["Skip this step", finishPart] });
}

function oneBrowser(list, i) {
  const b = list[i], share = [i / list.length, (i + 1) / list.length];
  const after = () => (i + 1 < list.length ? oneBrowser(list, i + 1) : finishPart());
  const here = (at) => () => walk(screens, { before: i ? () => oneBrowser(list, i - 1) : openOld, span: share, at });
  const screens = [
    { title: "Remove " + b.name + "?", text: "Firefox does its job now." + (b.how === "edge" ? " Windows only lets some people remove Edge, so we'll see." : " We'll check that nothing gets lost first."),
      yes: "Yes, remove " + b.name, other: ["Keep " + b.name, () => stopSaving(b, "You're keeping " + b.name, here(0), after)] },
    { title: "Are your " + b.name + " passwords in " + manager + "?", text: "Open " + manager + " and look for a few that you use. Passkeys don't move with them. If you sign in anywhere with a passkey saved in " + b.name + ", add another way to sign in there first.",
      yes: "Yes, or I had none", other: ["No, move them first", () => openPart("passwords")] },
    { title: "Are your bookmarks in Firefox?", text: "If not, open Firefox's import and choose " + b.name + ". Leave passwords unticked.", page: "firefoximport", yes: "Yes, or I had none" },
    removal(b, here(0), here(3), after),
  ];
  here(0)();
}

function removal(b, start, again, after) {
  if (b.how === "edge") return { title: "Look for Uninstall", text: "In the list of apps, find Microsoft Edge and click the three dots beside it. If Uninstall is there and not grey, choose it. Leave anything called WebView2 alone, because other programs need it.",
    page: "programs", yes: "Edge is gone", go: () => gone(b, again, after), other: ["I can't uninstall it", () => stopSaving(b, "Edge has to stay", again, after)] };
  if (b.how === "settings") return { title: "Uninstall " + b.name, text: "In the list of apps, find " + b.name + ", click the three dots beside it and choose Uninstall.", page: "programs", yes: "It's gone", go: () => gone(b, again, after) };
  return { title: "Ready to remove " + b.name, text: "Finish anything you're doing in " + b.name + ", because it will close. If Windows asks for permission, check that it names the company that makes " + b.name + ", then choose Yes.",
    yes: "Remove " + b.name, go: async () => {
      working("Removing " + b.name, "Watch for a question from Windows. This can take a minute.");
      let finished;
      try { finished = await call("old_browser_remove", { id: b.id }); } catch (e) { again(); return say(String(e)); }
      if (finished) return gone(b, again, after);
      show({ title: "Follow " + b.name + "'s own window", text: "Its remover has opened. If it offers to delete your browsing data as well, leave that unticked for now.", back: again, yes: "It's gone", go: () => gone(b, again, after) });
    } };
}

async function gone(b, again, after) {
  working("Checking", "This takes a moment.");
  let still, left = false;
  try { still = (await call("old_browsers")).some((o) => o.id === b.id); } catch (e) { again(); return say(String(e)); }
  if (still) { again(); return say(b.name + " is still on this computer."); }
  try { left = await call("old_browser_left", { id: b.id }); } catch { /* then we don't offer to delete it */ }
  if (!left) return show({ title: b.name + " is gone", text: "Firefox is your browser from now on.", go: after });
  show({ title: b.name + " is gone", text: "What it saved is still on this computer: passwords, history and bookmarks. Keeping it for a few weeks means you can go back. Deleting it is safer once you're sure that everything has moved.",
    yes: "Keep it for now", go: after, other: ["Delete it", () => forget(b, () => gone(b, again, after), after)] });
}

function forget(b, back, after) {
  show({ title: "Delete everything " + b.name + " saved?", text: "This can't be undone. It deletes the passwords, history, bookmarks and open tabs that " + b.name + " kept on this computer. Copies in an online account, such as Google's, stay there.",
    back, yes: "Delete it for good", go: async () => {
      working("Deleting", "This can take a minute.");
      try { await call("old_browser_forget", { id: b.id }); } catch (e) { forget(b, back, after); return say(String(e)); }
      show({ title: "Deleted", text: "Nothing from " + b.name + " is left in its folder on this computer.", go: after });
    } });
}

// For a browser that stays: it shouldn't collect passwords any more.
function stopSaving(b, title, back, after) {
  const how = { Chrome: ["chrome", "Click the three dots at the top right, then Passwords and autofill, Google Password Manager, and Settings on the left. Turn off \"Offer to save passwords\"."],
    Edge: ["edge", "Click the three dots at the top right, then Passwords, and open its settings. Turn off \"Offer to save passwords\"."] }[b.name];
  walk([
    { title, text: b.how === "edge" ? "That's fine. Microsoft only allows removing Edge in some countries, mainly in Europe. It does no harm if you don't use it." : "That's fine. Use Firefox for anything with a password." },
    { title: "Stop " + b.name + " saving passwords", text: how ? how[1] + " Then new passwords only go into your password manager." : "In " + b.name + "'s settings, look for Passwords and turn off the offer to save them.", page: how && how[0], yes: "It's off", other: ["Skip this", (onward) => onward()] },
  ], { before: back, after, span: [.9, 1] });
}
