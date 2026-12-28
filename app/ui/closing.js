"use strict";
// Step 3: closing accounts nobody uses, one at a time. There's no connection to anyone's email.
// The names come from the password file, from known leaks, and from what the person finds and types in.
const closing = (() => {
  const empty = { waiting: [], closed: [] };
  try { return { ...empty, ...JSON.parse(localStorage.getItem("closing")) }; } catch { return empty; }
})();
function keepClosing() { try { localStorage.setItem("closing", JSON.stringify(closing)); } catch { /* it only forgets */ } }
function wantClosed(id) { if (!closing.waiting.includes(id) && !closing.closed.includes(id)) closing.waiting.push(id); keepClosing(); }
function notWanted(id) { closing.waiting = closing.waiting.filter((w) => w !== id); keepClosing(); }

// At the end of step 2, before the to-do list: an account that gets closed doesn't need a new password.
function pickUnused(d, onward) {
  if (!d.closable.length) return onward(d);
  progress(.86);
  const picked = d.closable.filter(([, a]) => closing.waiting.includes(a.id)).map(([name]) => name);
  const offers = d.closable.map(([name, a]) => ({ item: name, title: a.name, why: a.name.toLowerCase() === name ? "" : name, ticked: picked.includes(name) }));
  show({ title: "Which of these don't you use any more?", text: "Tick any you'd like to be rid of, and we'll help you close them in the next step. If you're not sure, leave it. Your email, bank and other big accounts aren't on this list.",
    body: [boxes("unused", offers)], say: "The password file is deleted. We checked that it's gone.", yes: "Next", go: () => {
      const names = new Set(ticked("unused"));
      for (const [, a] of d.closable) notWanted(a.id);
      for (const [name, a] of d.closable) if (names.has(name)) wantClosed(a.id);
      onward({ ...d, sites: d.sites.filter((s) => !names.has(s.name)), unused: names.size, back: () => pickUnused(d, onward) });
    } });
}

function openClosing() {
  progress(.03);
  const waiting = closing.waiting.length;
  show({ title: waiting ? n(waiting, "account", "accounts") + " to close" : "Close accounts you don't use",
    text: "An account that's gone can't be hacked or leak your details. We open the right page for each one, and you close it there. " + (waiting ? "Most take a minute or two." : "First we look for accounts you may have forgotten."),
    yes: waiting ? "Start with the first" : "Start looking", go: waiting ? () => closeNext(0, lookForMore) : lookForMore,
    other: ["Skip this step", leaveClosing] });
}

const HOW = {
  hard: "This company wants a message or a form before it closes an account.",
  limited: "This company only closes accounts for people in some countries, so it may say no.",
  impossible: "This company doesn't let people close accounts. Take out your address, phone number and saved cards instead.",
};
// `skipped` is how many at the front of the list were left for later this time.
async function closeNext(skipped, after) {
  const id = closing.waiting[skipped];
  if (id === undefined) return closedAll(after);
  let a;
  try { [a] = await call("closing_about", { ids: [id] }); } catch (e) { return say(String(e)); }
  const total = closing.waiting.length - skipped, no = a.how === "impossible", body = [];
  progress(.1 + .3 * (skipped + closing.closed.length) / Math.max(1, closing.waiting.length + closing.closed.length));
  if (a.notes) body.push(el("p", "", "What to do there: " + a.notes));
  body.push(fold("I can't sign in", el("p", "soft", "On their page, choose \"Forgot password\". They'll send an email that lets you pick a new one. If no email comes, choose Not now and carry on.")));
  show({ title: (no ? "Empty your " : "Close your ") + a.name + " account",
    text: (a.careful ? "Think twice about this one. You may use it to sign in to other things, or it may hold email or money. If you're not sure, choose Not now. " : "") + (HOW[a.how] || (a.direct ? "Open the page and sign in." : a.page ? "We don't know this one's closing page. Open the site, sign in, and look in Settings or Account for \"Close\" or \"Delete account\"."
      : "We don't have a page for this one. Go to its website the way you usually do, sign in, and look in Settings or Account for \"Close\" or \"Delete account\"."))
      + (no ? "" : " Save anything you want to keep first, such as photos."),
    opens: a.page && { text: a.direct && !no ? "Open the closing page" : "Open " + a.name, work: () => call("closing_open", { id }) }, body,
    yes: no ? "It's emptied" : "It's closed", go: () => { notWanted(id); closing.closed.push(id); keepClosing(); closeNext(skipped, after); },
    other: ["Not now", () => closeNext(skipped + 1, after)], say: total > 1 ? n(total - 1, "more", "more") + " after this one." : "" });
}

async function closedAll(after) {
  const ids = closing.closed.filter((id) => !closedAll.told.has(id));
  if (!ids.length) return after();
  let all = [];
  try { all = await call("closing_about", { ids }); } catch { /* the names are only a reminder */ }
  progress(.42);
  walk([
    { title: "Watch for their emails", text: "Some companies send an email to check that it was really you, and the account only closes when you follow it. Look for those now. Only trust one you're expecting, from a company you just dealt with." },
    { title: "Take them out of " + manager, text: "Find these in " + manager + " and delete their logins, if they're there. Then your list only has accounts you still have.", body: [bullets(all.map((a) => a.name))], yes: "Done" },
  ], { span: [.4, .5], after: () => { ids.forEach((id) => closedAll.told.add(id)); after(); } });
}
closedAll.told = new Set(closing.closed);

// Looking for accounts that aren't among the saved passwords.
function lookForMore() {
  progress(.5);
  const label = el("label", "field", "Your email address"), box = el("input");
  box.type = "email";
  box.id = "address";
  box.autocomplete = "off";
  box.spellcheck = false;
  box.onkeydown = (e) => { if (e.key === "Enter") look(); };
  label.append(box);
  const look = () => { if (box.value.trim()) leaks(box.value.trim()); else { say("Type your email address first."); box.focus(); } };
  show({ title: "Look for accounts you've forgotten", text: "Old accounts often turn up in known leaks. We can ask a free service called XposedOrNot which leaks your address was in. It gets the address and nothing else.",
    body: [label], yes: "Look it up", go: look, other: ["Skip this", whichMail] });
}

async function leaks(address) {
  working("Looking", "This takes a few seconds.");
  let found;
  try { found = await call("closing_forgotten", { address }); } catch (e) { lookForMore(); $("address").value = address; return say(String(e)); }
  const fresh = found.filter((a) => !closing.waiting.includes(a.id) && !closing.closed.includes(a.id));
  progress(.6);
  if (!fresh.length) return show({ title: "Nothing new turned up", text: "That only covers leaks this service knows about, so there may still be old accounts elsewhere.", back: lookForMore, go: whichMail });
  show({ title: n(fresh.length, "company", "companies") + " had your address in a leak", text: "You may have an account there. Tick the accounts you don't want any more. If you still use one, give it a new password instead.", back: lookForMore,
    body: [boxes("leaks", fresh.map((a) => ({ item: a.id, title: a.name })), false)], go: () => { ticked("leaks").forEach(wantClosed); whichMail(); } });
}

function whichMail() {
  progress(.65);
  const pick = el("div", "answers");
  for (const id in MAIL) pick.append(button(MAIL[id].name, () => searchMail(id)));
  show({ title: "Where do you read your email?", text: "Your old welcome emails show what you signed up for. You look through them yourself. This app can't see your email.", body: [pick], back: lookForMore, other: ["Skip this", closeFound] });
}

const TYPE = " Type the name of each one you don't want below.";
function searchMail(id) {
  const list = {
    gmail: [
      { title: "Look through old welcome emails", text: "This opens Gmail with the search already done." + TYPE, page: "gmailwelcome" },
      { title: "Look at apps you use Google to sign in to", text: "These never show up among your passwords." + TYPE, page: "googlelinked" },
    ],
    outlook: [{ title: "Look through old welcome emails", text: "In Outlook, click the search box at the top, type welcome and press Enter." + TYPE, page: "outlookmail" }],
    other: [{ title: "Look through old welcome emails", text: "Open your email the way you usually do, and search it for the word welcome." + TYPE }],
  }[id];
  // Made fresh each time a screen is drawn, so it shows what's been added so far.
  for (const s of list) Object.defineProperty(s, "body", { enumerable: true, get: () => [adder()] });
  walk(list, { before: whichMail, span: [.7, .8], after: closeFound });
}

function adder() {
  const all = el("div"), label = el("label", "field", "Company name"), box = el("input"), hits = el("div", "hits"), added = el("ul", "added");
  box.type = "text";
  box.id = "company";
  box.autocomplete = "off";
  box.maxLength = 80;
  label.append(box);
  all.append(label, hits, added);
  const names = new Map();
  const draw = async () => {
    const unknown = closing.waiting.filter((id) => !names.has(id));
    if (unknown.length) (await call("closing_about", { ids: unknown }).catch(() => [])).forEach((a, i) => names.set(unknown[i], a.name));
    // The newest first, where it can be seen.
    added.replaceChildren(...[...closing.waiting].reverse().map((id) => {
      const li = el("li"), name = names.get(id) || id, off = button("Remove", () => { notWanted(id); draw(); box.focus(); });
      off.setAttribute("aria-label", "Remove " + name);
      li.append(el("span", "", name), off);
      return li;
    }));
  };
  const add = (id, name) => { wantClosed(id); names.set(id, name); box.value = ""; hits.replaceChildren(); say(name + " is on your list."); draw(); box.focus(); };
  let turn = 0;
  box.oninput = async () => {
    const mine = ++turn, typed = box.value.trim();
    const found = typed ? await call("closing_search", { typed }).catch(() => []) : [];
    if (mine !== turn) return;
    const exact = found.some((a) => a.name.toLowerCase() === typed.toLowerCase());
    hits.replaceChildren(...found.map((a) => button(a.name, () => add(a.id, a.name))),
      ...(typed.length > 1 && !exact ? [button("Add \"" + typed + "\"", () => add(typed, typed))] : []));
  };
  // Enter never picks a company the person didn't mean: only the exact name, or the only choice.
  box.onkeydown = async (e) => {
    if (e.key !== "Enter" || !box.value.trim()) return;
    const typed = box.value.trim().toLowerCase();
    await box.oninput();
    const choices = [...hits.children], pick = choices.find((b) => b.textContent.toLowerCase() === typed) || (choices.length === 1 && choices[0]);
    if (pick) pick.click(); else if (choices.length) say("Click the right name in the list.");
  };
  draw();
  return all;
}

function closeFound() { if (closing.waiting.length) closeNext(0, leaveClosing); else leaveClosing(); }

function leaveClosing() {
  const left = closing.waiting.length;
  if (!left) return finishPart();
  progress(.95);
  show({ title: n(left, "account is", "accounts are") + " left for another day", text: "They stay on the list in this app. If you plan to remove the app soon, put the list on your desktop. It has the links in it and works without the app.",
    yes: "Put the list on my desktop", other: ["No, thanks", finishPart], go: async () => {
      $("next").disabled = true;
      let name;
      try { name = await call("closing_save", { ids: closing.waiting }); } catch (e) { $("next").disabled = false; return say(String(e)); }
      show({ title: "The list is on your desktop", text: "It's called " + name + ". Open it when you have a few minutes, and close one or two at a time.", go: finishPart });
    } });
}
