"use strict";
// Setting up Bitwarden, moving the passwords, and the to-do page.
// Passwords never come to these screens. They only get site names and yes-or-no answers.
let chosen = null, clouds = [];
const step = (text, page) => ({ text, page });
const n = (count, one, many) => count + " " + (count === 1 ? one : many);

const ACCOUNT = [
  step("On paper, write four or more unrelated words, such as things you can see in different rooms. This will be your master password. It opens all your other passwords, so don't use it anywhere else."),
  step("Open the sign-up page. Type your email address, leave the region on bitwarden.com, and continue.", "bitwardensignup"),
  step("Open the email from Bitwarden and press Verify email. If it isn't there, look in your spam folder."),
  step("Type your master password and create the account. Keep the paper somewhere safe at home, because nobody can reset it for you, not even Bitwarden."),
  step("Click the Bitwarden button at the top right of Firefox and sign in. If you can't see it, click the puzzle piece."),
];
const TWO_STEP = [
  step("On your phone, install an authenticator app if you don't have one. Google Authenticator and Microsoft Authenticator are both free. No smartphone? Use Email instead of Authenticator app in the steps below."),
  step("Open Bitwarden's two-step login page. If it asks, sign in first. You can also find it under Settings, then Security.", "bitwardentwostep"),
  step("Beside Authenticator app, choose Manage. Type your master password, scan the square code with your phone's app, then type the six numbers it shows and turn it on."),
  step("On the same page, choose View recovery code. Copy it onto the same paper, by hand. It lets you in if you lose your phone."),
  step("Also write your email password on the paper. Bitwarden sends codes to your email, so if that password is only inside Bitwarden, a lost computer could lock you out of both."),
];
const PHONE = [
  step("Install Bitwarden Password Manager from your phone's app store. Check that it's by Bitwarden Inc."),
  step("Sign in with the same email and master password, then follow its steps for filling in passwords."),
];
const EXPORT = {
  chrome: ["Chrome", [
    step("Open Chrome.", "chrome"),
    step("Click the three dots at the top right, then Passwords and autofill, then Google Password Manager. In the page that opens, choose Settings on the left."),
    step("Beside Export passwords, choose Download file. Type your Windows PIN or password if it asks."),
  ]],
  edge: ["Edge", [
    step("Open Edge.", "edge"),
    step("Click the three dots at the top right, then Passwords."),
    step("Click the three dots beside your saved passwords and choose Export passwords. Type your Windows PIN or password if it asks."),
  ]],
  firefox: ["Firefox", [
    step("Open Firefox's passwords. If the wrong page opens, click the three lines at the top right, then Passwords.", "firefoxpasswords"),
    step("Click the three dots at the top right and choose Export Passwords. Type your Windows PIN or password if it asks."),
  ]],
};
const SAVE_FILE = step("Save the file in Downloads. Don't open it or send it to anyone, because your passwords are readable in it. We'll delete it together in a few minutes.");
const DIRECT = [
  step("Get Bitwarden's Windows program from its download page, not from the Microsoft Store. Install it and sign in.", "bitwardendownload"),
  step("In its menu, choose File, then Import data. Pick your old browser, then Import directly from browser."),
  step("You won't get the list of passwords to change this way, because this app never sees them."),
];

function draw(headline, summary, back, shown, ...parts) {
  goBack = back;
  $("counts").hidden = true;
  $("headline").textContent = headline;
  $("summary").textContent = summary;
  $("results").onchange = null;
  $("results").replaceChildren(...parts);
  $("results").scrollTop = 0;
  buttons(...shown);
  $("next").disabled = false;
  $("headline").focus();
}
function next(text, work) { $("next").textContent = text; $("next").onclick = work; }
function plainButton(text, work) {
  const b = el("button", "open", text);
  b.type = "button";
  b.onclick = work;
  return b;
}
function tick(id, title, why, checked) {
  const o = choice({ item: id, title, why }, checked);
  o.firstChild.id = "tick-" + id;
  return o;
}
// The main button waits until every one of these is ticked.
function waitForAll(box) {
  const count = () => { $("next").disabled = [...box.querySelectorAll("input")].some((i) => !i.checked); };
  $("results").onchange = count;
  count();
}
function working(headline, summary) {
  say("");
  draw(headline, summary, () => {}, [], group("Working on it", "Please leave this window open.", el("div", "bar")));
}
function fold(title, ...parts) {
  const d = el("details", "fold");
  d.append(el("summary", "", title), ...parts);
  return d;
}
function fileStillHere() {
  say("The password file is still on this computer, and anyone could open it. Delete it first, or press Close again to leave it there.");
}

function openBitwarden() {
  say("");
  const sure = el("div");
  sure.append(
    tick("twostep", "Two-step login is on", "Bitwarden now wants a code as well as your master password.", false),
    tick("paper", "My master password and recovery code are on paper", "Not in a photo or a file.", false),
    tick("email", "I can get into my email without Bitwarden", "Its password is on the paper too, or you know it by heart.", false));
  next("Next: move your passwords", openMove);
  draw("Set up Bitwarden", "It remembers a different strong password for every site, so you only remember one. The free plan is enough. Have a pen, paper and your phone ready.",
    home, ["next", "back", "close"],
    group("1. Make your account", "Already have one? Go to part 2.", stepList(ACCOUNT)),
    group("2. Make sure you can't get locked out", "", stepList(TWO_STEP)),
    group("3. Add it to your phone", "", stepList(PHONE)),
    group("Before you go on", "Tick each one when it's true. We never ask for any of these passwords.", sure));
  waitForAll(sure);
}

function openMove() {
  say("");
  const steps = el("div");
  const pick = el("fieldset", "browsers");
  pick.append(el("legend", "", "Where are your passwords now?"));
  const showSteps = (id) => steps.replaceChildren(stepList([...EXPORT[id][1], SAVE_FILE]));
  for (const id in EXPORT) {
    const label = el("label"), r = el("input");
    r.type = "radio";
    r.name = "browser";
    r.checked = id === "chrome";
    r.onchange = () => showSteps(id);
    label.append(r, el("span", "", EXPORT[id][0]));
    pick.append(label);
  }
  showSteps("chrome");
  next("Choose the file", choose);
  draw("Move your passwords", "Your old browser saves them in a file, this app checks it, and Bitwarden brings it in. Your old browser keeps its copy for now.",
    openBitwarden, ["next", "back", "close"],
    group("1. Save them in a file", "", pick, steps),
    group("2. Let this app check the file", "Press Choose the file. We look for passwords that are easy to guess, used twice, or in known leaks. To check for leaks, we send Have I Been Pwned the first five characters of each password's scrambled fingerprint. The passwords themselves never leave this computer."),
    fold("Rather not make a file?", stepList(DIRECT)));
}

async function choose() {
  $("next").disabled = true;
  say("Choose the file in the window that opened.");
  let picked = false, problem = "";
  try { picked = await call("passwords_choose"); } catch (e) { problem = String(e); }
  if (picked) return read(openMove);
  $("next").disabled = false;
  say(problem);
}

async function read(otherwise) {
  working("Checking the file", "We're looking for passwords worth changing. This can take a minute.");
  try { chosen = await call("passwords_read"); } catch (e) { otherwise(); return say(String(e)); }
  drawChosen();
}

function drawChosen() {
  const { report, name, folder, cloud } = chosen;
  const parts = [];
  if (cloud) parts.push(group("This file may already be online", "It's in a folder that " + cloud + " copies to the internet. Carry on, and we'll tell you how to remove that copy at the end."));
  if (report.unchecked) parts.push(group("We couldn't check for leaks",
    n(report.unchecked, "password wasn't", "passwords weren't") + " compared with known leaks. Check that you're online. Reason: " + report.unchecked_why,
    plainButton("Check for leaks again", () => read(drawChosen))));
  const sure = el("div");
  sure.append(tick("moved", "I can see my logins in Bitwarden", "Open two or three and check that they look right.", false));
  parts.push(group("1. Bring the file into Bitwarden", "", stepList([
    step("Open Bitwarden's import page. If it asks, sign in first.", "bitwardenimport"),
    step(report.source === "firefox" ? "For File format, choose Firefox (csv)." : "For File format, choose Chrome. It's the right choice for Edge and Brave files too."),
    step("Choose the file " + name + " in your " + folder + " folder, then press Import data. Do this only once, or you'll get everything twice."),
    step("It should say that " + n(report.total, "item was", "items were") + " imported."),
  ])));
  parts.push(group("2. Check that they arrived", "", sure));
  parts.push(fold("It isn't working", el("p", "about", "Nothing is lost. Your passwords are still in your old browser. Delete the file now, and try again another day."),
    plainButton("Delete the file and stop", () => remove(true))));
  next("Delete the password file", () => remove(false));
  draw(n(report.total, "login", "logins") + " found", "The file is still on this computer. As soon as your logins are in Bitwarden, we'll delete it.",
    openMove, ["next", "back", "close"], ...parts);
  waitForAll(sure);
}

async function remove(stop) {
  working("Deleting the file", "This takes a moment.");
  let d;
  try { d = await call("passwords_delete"); } catch (e) { drawChosen(); return say(String(e)); }
  clouds = d.clouds;
  drawDeleted(d, stop);
}

function reasons(s) {
  const why = [];
  if (s.leaked) why.push("This password is in a known leak.");
  const same = s.same_as;
  if (same.length) why.push("Same password as " + (same.length < 3 ? same.join(" and ") : same[0] + " and " + (same.length - 1) + " others") + ".");
  if (s.weak) why.push("Easy to guess.");
  if (s.important) why.push("An account worth protecting first.");
  return why.join(" ");
}

function drawDeleted(d, stop) {
  const parts = [];
  if (d.others.length) {
    const list = el("ul");
    d.others.forEach((o) => list.append(el("li", "", o)));
    const s = group("There are other password files", "These look like passwords saved from a browser. Unless you're keeping them on purpose, delete them too. This can't be undone.", list);
    s.append(plainButton("Delete these too", async () => {
      try { await call("passwords_delete_others"); s.replaceWith(group("Those files are deleted too", "")); say(""); } catch (e) { say(String(e)); }
    }));
    parts.push(s);
  }
  if (clouds.length) parts.push(group("Remove the copy online", "The file was in a folder that is copied to the internet, so a copy may still be there.", stepList(clouds.map((c) => c === "OneDrive"
    ? step("Open OneDrive online, choose Recycle bin on the left, and delete the password file there.", "onedrivesite")
    : step("Sign in to " + c + " on its website, look under deleted files, and delete the password file there.")))));
  if (stop) {
    next("Try again", openMove);
    return draw("The file is deleted", "We checked that it's gone. Your passwords are still in your old browser.", home, ["next", "back", "close"], ...parts);
  }
  const risky = d.sites.filter((s) => s.leaked || s.weak || s.same_as.length || s.important);
  const fine = d.sites.filter((s) => !risky.includes(s));
  const box = el("div");
  box.id = "sites";
  box.append(...risky.map((s) => choice({ item: s.name, title: s.name, why: reasons(s) }, true)));
  if (risky.length) parts.push(group("Worth a new password", "Untick any you don't use. The page we save lists the sites, but not these reasons.", box));
  const more = el("div");
  more.id = "fine";
  more.append(...fine.map((s) => choice({ item: s.name, title: s.name, why: "" }, false)));
  if (fine.length) parts.push(fold(n(fine.length, "other site", "other sites") + (d.all_checked ? " with nothing to fix" : ", not checked for leaks"), more));
  parts.push(group("Passwords in another browser too?", "", plainButton("Move those as well", openMove)));
  next("Save my to-do list", save);
  draw("The file is deleted", "We checked that it's gone. Now for the passwords worth changing. You don't have to do them today, so we'll put a list on your desktop.",
    home, d.sites.length ? ["next", "back", "close"] : ["back", "close"], ...parts);
  const count = () => { $("next").disabled = !(ticked("sites").length + ticked("fine").length); };
  $("results").onchange = count;
  count();
  drawDeleted.again = () => drawDeleted({ ...d, others: [] }, false);
}

async function save() {
  const sites = [...ticked("sites"), ...ticked("fine")];
  working("Making your list", "We're asking each site where its change-password page is. This can take a minute.");
  let name;
  try { name = await call("todo_save", { sites }); } catch (e) { drawDeleted.again(); return say(String(e)); }
  done.add("passwords");
  next("Open the list", () => call("todo_open").catch((e) => say(String(e))));
  draw("Your list is on the desktop", "It's called " + name + ". It works without this app and has no passwords in it.",
    () => drawDeleted.again(), ["next", "back", "close"],
    group("What happens now", "", stepList([
      step("Open the list and start with your email. Do a few at a time."),
      step("Let Bitwarden make each new password. You never have to remember them."),
      step("Keep the passwords in your old browser until everything on the list is ticked. The last item says how to remove them."),
    ]), plainButton("Next: protect your big accounts", openAccounts)));
}
