"use strict";
// Step 1: why a password manager matters, Firefox with everything added, and a Bitwarden account.
const WHY = [
  { title: "Your passwords come first",
    text: "When a website is hacked, criminals try the stolen passwords on email, banks and shops. If you use the same password in two places, one leak opens both." },
  { title: "A password manager fixes that",
    text: "It makes a different strong password for every site, remembers them all and fills them in for you. You only remember one. If you do just one thing in this app, do this." },
  { title: "Why not save them in the browser?",
    text: "We'll add Bitwarden, which is free and keeps them safer:",
    body: () => [bullets([
      "Password-stealing programs look for the ones saved in browsers. Bitwarden locks yours with a master password only you know.",
      "A browser fills them in for anyone at your computer. Bitwarden locks itself when you close Firefox.",
      "Not even Bitwarden can read them, and they work on your phone too.",
    ]), el("p", "soft", "A harmful program could still read them while Bitwarden is unlocked, so we protect the computer too.")] },
];
const SIGN_UP = [
  { title: "Get a pen and paper", text: "You'll write down a few things that must never be only on the computer. Have your phone ready too.", yes: "I have them" },
  { title: "Make up your master password", text: "Write four or more unrelated words on the paper, such as things you can see in different rooms. This one opens all your other passwords, so don't use it anywhere else.", yes: "It's on paper" },
  { title: "Start your free account", text: "Type your email address, leave the region on bitwarden.com, and continue.", page: "bitwardensignup" },
  { title: "Check your email", text: "Open the message from Bitwarden and press Verify email. If it isn't there, look in your spam folder." },
  { title: "Type your master password", text: "Create the account with the words from your paper. Then keep the paper somewhere safe at home. Nobody can reset this password for you, not even Bitwarden.", yes: "My account is ready" },
];
const LOCK = [
  { title: "Sign in to Bitwarden in Firefox", text: "Click the Bitwarden button at the top right of Firefox and sign in. If you can't see it, click the puzzle piece.", page: "firefox" },
  { title: "Get an app for sign-in codes", text: "On your phone, install Google Authenticator or Microsoft Authenticator. Both are free. No smartphone? Skip this one, and choose Email instead of Authenticator app on the next screens." },
  { title: "Open two-step login", text: "This makes Bitwarden ask for a code as well as your master password. If the page asks, sign in first. You can also find it under Settings, then Security.", page: "bitwardentwostep" },
  { title: "Turn it on", text: "Beside Authenticator app, choose Manage and type your master password. Scan the square code with your phone's app, then type the six numbers it shows.", yes: "It's on" },
  { title: "Write down the recovery code", text: "On the same page, choose View recovery code. Copy it onto your paper by hand, not in a photo. It lets you in if you lose your phone.", yes: "It's on paper" },
  { title: "Write down your email password", text: "Put it on the same paper. If it were only inside Bitwarden, losing this computer could lock you out of both.", yes: "I can get into my email without Bitwarden" },
  { title: "Put Bitwarden on your phone", text: "Install Bitwarden Password Manager from your phone's app store. Check that it's by Bitwarden Inc. Then sign in with the same email and master password.", yes: "It's on my phone", other: ["Skip this", (onward) => onward()] },
];
const plain = (list) => list.map((s) => ({ ...s, body: s.body && s.body() }));

async function openBrowser() {
  working("Looking at Firefox", "This takes a moment.");
  let setup;
  try { setup = await call("firefox_setup"); } catch (e) {
    return show({ title: "We couldn't look at Firefox", text: "Nothing has been changed.", yes: "Try again", go: openBrowser, say: "Reason: " + e });
  }
  const bitwarden = setup.offers.find((o) => o.item === "bitwarden");
  const others = setup.other_managers.join(" and ");
  if (others && !["ours", "already"].includes(bitwarden?.state)) {
    progress(.05);
    return show({ title: "You already have " + others, text: "Good. It gives every site its own password, which is one of the best things you can do. Keep using it, because two password managers get in each other's way.",
      yes: "Keep " + others, go: () => { manager = others; remember(); install(setup, false, openBrowser); },
      other: ["Use Bitwarden instead", () => { manager = "Bitwarden"; remember(); install(setup, true, openBrowser); }] });
  }
  walk(plain(WHY), { span: [0, .15], after: () => install(setup, true, () => last(plain(WHY), { span: [0, .15], after: () => install(setup, true, openBrowser) })) });
}

function install(setup, bitwarden, before) {
  progress(.18);
  const by = (...s) => setup.offers.filter((o) => s.includes(o.state));
  const missing = setup.firefox === "missing", usable = missing || setup.firefox === "ready";
  const onward = () => afterInstall(setup, bitwarden, before, false);
  if (setup.problem) return show({ title: "Firefox isn't ready yet", text: setup.problem, yes: "Look again", go: openBrowser, back: before, other: ["Skip this", onward] });

  const ready = (usable ? by("ready") : []).map((o) => (o.item === "bitwarden" ? { ...o, ticked: bitwarden } : o)), ours = by("ours");
  const body = [], list = el("div");
  const fill = () => list.replaceChildren(bullets(ready.filter((o) => ticked("ready").includes(o.item)).map((o) => o.title)));
  if (ready.length) body.push(list, fold("Choose what to add", boxes("ready", ready)));
  if (ours.length) body.push(fold("What this app already added",
    el("p", "soft", "Undoing puts Firefox's settings back as they were. Add-ons are removed along with their own settings, but not your Bitwarden account."),
    boxes("ours", ours, true), button("Undo the ticked ones", () => {
      const items = ticked("ours");
      if (items.length) undoFirefox(items); else say("Tick at least one first.");
    })));
  const rest = by("already", "managed", "unknown");
  if (rest.length) body.push(fold("Left as it is", bullets(rest.map((o) => o.title + ". " + o.note))));

  const some = ready.some((o) => o.ticked);
  show({ title: missing ? "Get Firefox, ready to go" : some ? "Make Firefox safer" : "Firefox is set up",
    text: missing ? "Firefox blocks more ads and scams than Chrome or Edge. We'll get it from Mozilla and set up these for you:"
      : some ? "We'll set up these for you, for everyone who uses Firefox on this computer:" : "The parts we add are already there.",
    body, back: before, yes: missing ? "Install Firefox" : some ? "Set up Firefox" : "Next",
    other: some && !missing ? ["Skip this", onward] : undefined,
    go: () => {
      const items = ready.length ? ticked("ready") : [];
      if (items.length) return change(items, bitwarden, before);
      if (missing) return say("Tick at least one thing to add first.");
      onward();
    } });
  if (ready.length) { $("body").onchange = fill; fill(); }
}

async function change(items, bitwarden, before) {
  working("Setting up Firefox", PERMISSION + " If Firefox has to be downloaded, this can take a few minutes.");
  let problem = "", setup;
  try { await call("firefox_change", { on: true, items }); } catch (e) { problem = String(e); }
  if (problem) return show({ title: "That didn't fully work", text: problem, yes: "Try again", go: openBrowser });
  try { setup = await call("firefox_setup"); } catch { return openBrowser(); }
  afterInstall(setup, items.includes("bitwarden") || (bitwarden && !setup.other_managers.length), before, true);
}

async function undoFirefox(items) {
  working("Undoing", PERMISSION);
  let problem = "";
  try { await call("firefox_change", { on: false, items }); } catch (e) { problem = String(e); }
  show(problem ? { title: "That didn't fully work", text: problem, yes: "Look again", go: openBrowser }
    : { title: "Undone", text: "Firefox's earlier settings are back. They take effect the next time Firefox opens.", yes: "Next", go: allParts });
}

function afterInstall(setup, bitwarden, before, changed) {
  const uses = found.some((f) => f.id === "browser" && f.status === "good");
  const on = (item) => setup.offers.some((o) => o.item === item && o.state === "ours");
  const list = [];
  if (changed) list.push({ title: "Open Firefox", text: "If Firefox is open, close all its windows first. Then open it, and click through its short welcome if it shows one. The new parts can take a minute to appear.", page: "firefox" });
  if (!uses && setup.firefox !== "unknown") list.push(
    { title: "Bring over your bookmarks", text: "In the window that opens, choose your old browser. If it offers passwords too, untick them. Those go into Bitwarden.", page: "firefoximport", other: ["I don't use bookmarks", (onward) => onward()] },
    { title: "Make Firefox your main browser", text: "Then links open in Firefox by themselves. In Default apps, choose Firefox, then press Set default.", page: "browsers" });
  if (changed && on("scams")) list.push({ title: "See the scam blocker work", text: "This opens a harmless test address. Firefox should say \"We're having trouble finding that site\". If you ever see that on another site, check the address for spelling mistakes before anything else.", page: "blockedtest", other: ["Skip this", (onward) => onward()] });
  if (changed) list.push({ title: "One message you can ignore", text: "Firefox may say \"Your browser is being managed by your organization\". That's this app's settings. Nobody is watching you." });

  const span = [.2, .45], options = { before, span, after: () => (bitwarden ? account(back) : finishPart()) };
  const back = () => (list.length ? last(list, options) : before());
  if (list.length) walk(list, options); else options.after();
}

function account(before) {
  progress(.47);
  const again = () => account(before);
  const lock = (back) => walk(LOCK, { before: back, span: [.72, 1], after: finishPart });
  show({ title: "Do you have a Bitwarden account?", text: "If not, we'll make one now. The free plan is enough.", back: before,
    yes: "No, let's make one", go: () => {
      const options = { before: again, span: [.5, .7], after: () => lock(() => last(SIGN_UP, options)) };
      walk(SIGN_UP, options);
    }, other: ["Yes, I have one", () => lock(again)] });
}
