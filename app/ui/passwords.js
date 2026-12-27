"use strict";
// Step 2: moving the passwords into Bitwarden, and the to-do page.
// Passwords never come to these screens. They only get site names and yes-or-no answers.
let chosen = null;
const WHERE = {
  chrome: ["Chrome", [
    { title: "Open Chrome's passwords", text: "In Chrome, click the three dots at the top right, then Passwords and autofill, then Google Password Manager. In the page that opens, choose Settings on the left.", page: "chrome" },
    { title: "Download the file", text: "Beside Export passwords, choose Download file. Type your Windows PIN or password if it asks." },
  ]],
  edge: ["Edge", [
    { title: "Open Edge's passwords", text: "In Edge, click the three dots at the top right, then Passwords.", page: "edge" },
    { title: "Export them", text: "Click the three dots beside your saved passwords and choose Export passwords. Type your Windows PIN or password if it asks." },
  ]],
  firefox: ["Firefox", [
    { title: "Open Firefox's passwords", text: "If the wrong page opens, click the three lines at the top right, then Passwords.", page: "firefoxpasswords" },
    { title: "Export them", text: "Click the three dots at the top right and choose Export Passwords. Type your Windows PIN or password if it asks." },
  ]],
  other: ["Another browser", [
    { title: "Find its passwords", text: "Open that browser's settings and look for Passwords or Autofill. Brave, Opera and Vivaldi keep them where Chrome does." },
    { title: "Export them", text: "Look for Export passwords, and choose a CSV file if it asks what kind." },
  ]],
};
const SAVE_FILE = { title: "Save it in Downloads", text: "Don't open the file or send it to anyone, because your passwords can be read in it. We'll delete it together in a few minutes.", yes: "It's saved" };
const DIRECT = [
  { title: "Get Bitwarden's Windows program", text: "Take it from its download page, not from the Microsoft Store. Install it and sign in.", page: "bitwardendownload" },
  { title: "Import straight from the browser", text: "In its menu, choose File, then Import data. Pick your old browser, then Import directly from browser.", yes: "They're in Bitwarden" },
  { title: "Change the important ones yourself", text: "This way, this app never sees your passwords, so it can't make a list of the ones to change. Start with your email and your bank." },
];

function openPasswords() {
  progress(.05);
  if (manager !== "Bitwarden") return show({ title: "Are all your passwords in " + manager + "?", text: "Your browser may have saved some as well. " + manager + " can bring those in itself. Look for Import in its menu or settings. If you save them in a file first, delete that file straight afterwards.", yes: "They're all there", go: finishPart });
  const pick = el("div", "answers");
  for (const id in WHERE) pick.append(button(WHERE[id][0], () => exporting(id)));
  show({ title: "Where are your passwords now?", text: "If they're in more than one browser, pick any. We'll come back for the others.", body: [pick],
    other: ["I never saved any", finishPart] });
}

function exporting(id) {
  const direct = () => walk(DIRECT, { before: () => exporting(id), span: [.1, 1], after: finishPart });
  const list = [...WHERE[id][1], SAVE_FILE, { title: "Let this app check the file",
    text: "We look for passwords that are easy to guess, used twice or in known leaks. Your passwords never leave this computer.",
    body: [fold("How the leak check works", el("p", "soft", "We send Have I Been Pwned the first five characters of each password's scrambled fingerprint, and it answers with every leak that starts the same. It can't tell what your password is."))],
    yes: "Choose the file", go: choose }];
  list[0] = { ...list[0], other: ["I'd rather not make a file", direct] };
  exporting.back = () => last(list, { before: openPasswords, span: [.1, .4] });
  walk(list, { before: openPasswords, span: [.1, .4] });
}

async function choose() {
  $("next").disabled = true;
  say("Choose the file in the window that opened.");
  let picked = false, problem = "";
  try { picked = await call("passwords_choose"); } catch (e) { problem = String(e); }
  if (picked) return read(exporting.back);
  $("next").disabled = false;
  say(problem);
}

async function read(otherwise) {
  working("Checking the file", "We're looking for passwords worth changing. This can take a minute.");
  try { chosen = await call("passwords_read"); } catch (e) { otherwise(); return say(String(e)); }
  bringIn();
}

const bringScreens = () => {
  const { report, name, folder, cloud } = chosen, body = [];
  if (cloud) body.push(el("p", "", "The file is in a folder that " + cloud + " copies to the internet. Carry on, and we'll tell you how to remove that copy at the end."));
  if (report.unchecked) body.push(el("p", "", "We couldn't compare " + n(report.unchecked, "password", "passwords") + " with known leaks. Check that you're online. Reason: " + report.unchecked_why),
    button("Check for leaks again", () => read(bringIn)));
  return [
    { title: n(report.total, "login", "logins") + " found", text: "Now we bring them into Bitwarden. After that, we delete the file.", body },
    { title: "Open Bitwarden's import page", text: "If it asks, sign in first.", page: "bitwardenimport" },
    { title: "Choose the file format", text: report.source === "firefox" ? "On that page, for File format, choose Firefox (csv)." : "On that page, for File format, choose Chrome. It's the right choice for Edge and Brave files too." },
    { title: "Import the file", text: "Choose the file " + name + " in your " + folder + " folder, then press Import data. Do this only once, or you'll get everything twice. It should say that " + n(report.total, "item was", "items were") + " imported." },
    { title: "Did they arrive?", text: "Look in Bitwarden, open two or three logins and check that they look right. If they do, we'll delete the file now.",
      yes: "Yes, delete the password file", go: () => remove(false), other: ["No, it isn't working", (_, to) => stopMoving(() => to(4))] },
  ];
};
function bringIn(at = 0) { walk(bringScreens(), { before: exporting.back, span: [.45, .75], at }); }

function stopMoving(back) {
  show({ title: "Nothing is lost", text: "Your passwords are still in your old browser. Delete the file now, and try again another day.", back, yes: "Delete the file and stop", go: () => remove(true) });
}

async function remove(stop) {
  working("Deleting the file", "This takes a moment.");
  let d;
  try { d = await call("passwords_delete"); } catch (e) { bringIn(4); return say(String(e)); }
  progress(.8);
  const list = [];
  if (d.others.length) list.push({ title: "There are other password files", text: "These look like passwords saved from a browser. Unless you're keeping them on purpose, delete them too. This can't be undone.",
    body: [bullets(d.others)], yes: "Delete these too", go: async (onward) => {
      try { await call("passwords_delete_others"); onward(); } catch (e) { say(String(e)); }
    }, other: ["Keep them", (onward) => onward()] });
  for (const c of d.clouds) list.push(c === "OneDrive"
    ? { title: "Remove the copy online", text: "The file was in a folder that OneDrive copies to the internet. Choose Recycle bin on the left, and delete the password file there.", page: "onedrivesite" }
    : { title: "Remove the copy online", text: "The file was in a folder that " + c + " copies to the internet. Sign in to " + c + " on its website, look under deleted files, and delete the password file there." });
  const after = () => (stop ? show({ title: "The file is deleted", text: "We checked that it's gone. Your passwords are still in your old browser.", yes: "Try again", go: openPasswords, other: ["Do this another day", allParts] }) : pickSites(d));
  if (list.length) walk(list, { span: [.8, .85], after }); else after();
}

function reasons(s) {
  const why = [], same = s.same_as;
  if (s.leaked) why.push("This password is in a known leak.");
  if (same.length) why.push("Same password as " + (same.length < 3 ? same.join(" and ") : same[0] + " and " + (same.length - 1) + " others") + ".");
  if (s.weak) why.push("Easy to guess.");
  if (s.important) why.push("An account worth protecting first.");
  return why.join(" ");
}

function pickSites(d) {
  progress(.87);
  const risky = d.sites.filter((s) => s.leaked || s.weak || s.same_as.length || s.important), fine = d.sites.filter((s) => !risky.includes(s));
  const offers = (l) => l.map((s) => ({ item: s.name, title: s.name, why: reasons(s) })), body = [];
  if (!d.sites.length) return another("The file is deleted", "We checked that it's gone.");
  if (risky.length) body.push(boxes("sites", offers(risky), true));
  if (fine.length) body.push(fold(n(fine.length, "other site", "other sites") + (d.all_checked ? " with nothing to fix" : ", not checked for leaks"), boxes("fine", offers(fine), false)));
  show({ title: "The file is deleted", text: (risky.length ? n(risky.length, "site is", "sites are") + " worth a new password. " : "") + "You don't have to do that today. We'll put a list on your desktop, without the reasons shown here. Untick any site you don't use.",
    body, yes: "Save my to-do list", go: () => save(d), other: ["I don't want a list", () => another("No list, then", "You can still change passwords whenever you like.")] });
  const count = () => { $("next").disabled = !(ticked("sites").length + ticked("fine").length); };
  $("body").onchange = count;
  count();
}

async function save(d) {
  const sites = [...ticked("sites"), ...ticked("fine")];
  working("Making your list", "We're asking each site where its change-password page is. This can take a minute.");
  let name;
  try { name = await call("todo_save", { sites }); } catch (e) { pickSites(d); return say(String(e)); }
  another("Your list is on the desktop", "It's called " + name + ". Do a few sites at a time, starting with your email, and let Bitwarden make each new password.",
    button("Open the list", () => call("todo_open").catch((e) => say(String(e)))));
}

function another(title, text, ...body) {
  progress(.95);
  show({ title, text: text + " Do you have passwords in another browser too?", body, yes: "No, that's all", go: finishPart, other: ["Yes, move those as well", openPasswords] });
}
