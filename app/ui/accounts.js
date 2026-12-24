"use strict";
// The big accounts: is anyone else in the email, then a new password and a second lock.
// The app can't see any account. The person looks and answers, so it never says an account is safe.
const SIGN_IN = "If it asks you to sign in, check that the address at the top is ";
const MAIL = {
  gmail: { name: "Gmail", questions: [
    { ask: "Do you recognize every device?", yes: "Yes, they're all mine",
      look: [step("Open the devices signed in to your Google account. " + SIGN_IN + "accounts.google.com.", "googledevices"),
        step("Look at each phone, computer and place. An old phone of yours is fine. The place can be off by a city or two.")],
      fix: [step("Click the device you don't know and choose Sign out."),
        step("If it's a device you no longer have, sign it out too.")] },
    { ask: "Are the recovery phone and email yours?", yes: "Yes, both are mine",
      look: [step("Open the recovery phone. Google uses it to let you back in.", "googlephone"),
        step("Then open the recovery email.", "googleemail"),
        step("Both should be ones you use today. Having none isn't a sign of trouble, but add one so you can get back in.")],
      fix: [step("On the same two pages, remove any number or address that isn't yours, and add your own.")] },
    { ask: "Is your mail going only to you?", yes: "Yes, nothing strange there",
      look: [step("Open Gmail's forwarding page. \"Disable forwarding\" should be selected, unless you set up forwarding yourself.", "gmailforwarding"),
        step("Open the filters. Look for any you didn't make, above all ones that forward, delete or skip the inbox.", "gmailfilters")],
      fix: [step("Choose Disable forwarding, then Save Changes at the bottom.", "gmailforwarding"),
        step("Delete each filter you didn't make.", "gmailfilters")] },
    { ask: "Do you recognize every connected app?", yes: "Yes, I know them all",
      look: [step("Open the apps and sites that can reach your Google account.", "googleapps"),
        step("Look for names you don't know or no longer use.")],
      fix: [step("Click each one you don't want, then delete its connections or remove its access. You can always connect it again.")] },
  ], lock: [
    step("Open Google's password page and choose a new password. Four unrelated words work well.", "googlepassword"),
    step("Write it on the same paper as your Bitwarden password, then save it in Bitwarden too."),
    step("Open 2-Step Verification and turn it on. Add your authenticator app, or a passkey if you'd rather use your fingerprint or PIN.", "googletwostep"),
    step("On the same page, choose Backup codes and copy a few onto the paper. They let you in if you lose your phone."),
  ], leave: step("Open your devices again and sign out any that aren't in front of you.", "googledevices") },
  outlook: { name: "Outlook, Hotmail or Live", questions: [
    { ask: "Were all the sign-ins you?", yes: "Yes, they were all me",
      look: [step("Open your Microsoft account's security page and find your sign-in activity. " + SIGN_IN + "login.live.com or login.microsoftonline.com.", "microsoftactivity"),
        step("Look for successful sign-ins from places you haven't been. Unsuccessful ones are strangers guessing, which is common and means they didn't get in."),
        step("Then look at the devices on your account.", "microsoftdevices")],
      fix: [step("Remove any device you don't know.", "microsoftdevices"),
        step("Open how you sign in, scroll down and choose Sign out everywhere. It can take a day to work on every device.", "microsoftsignin")] },
    { ask: "Are the phone and email for signing in yours?", yes: "Yes, they're all mine",
      look: [step("Open the ways to prove who you are. Each phone number, email address and app there can be used to get in.", "microsoftsignin")],
      fix: [step("Add your own phone or email first, so you don't lock yourself out."),
        step("Then open each one that isn't yours and remove it. Remove any app passwords as well.", "microsoftsignin")] },
    { ask: "Is your mail going only to you?", yes: "Yes, nothing strange there",
      look: [step("Open Outlook's forwarding page. It should be off, unless you turned it on yourself.", "outlookforwarding"),
        step("Open the rules. Look for any you didn't make, above all ones that forward, delete or move messages.", "outlookrules")],
      fix: [step("Turn off forwarding and save.", "outlookforwarding"),
        step("Delete each rule you didn't make.", "outlookrules")] },
    { ask: "Do you recognize every connected app?", yes: "Yes, I know them all",
      look: [step("Open the apps that can reach your Microsoft account.", "microsoftapps"),
        step("Look for names you don't know or no longer use.")],
      fix: [step("Beside each one you don't want, choose Don't allow. You can always connect it again.")] },
  ], lock: [
    step("Open Microsoft's password page and choose a new password. Four unrelated words work well.", "microsoftpassword"),
    step("Write it on the same paper as your Bitwarden password, then save it in Bitwarden too."),
    step("Open how you sign in, choose Add a new way to sign in or verify, and add your authenticator app or a passkey. Then turn on Two-step verification further down.", "microsoftsignin"),
    step("It gives you a recovery code. Copy it onto the paper. It lets you in if you lose your phone."),
  ], leave: step("Open how you sign in, scroll down and choose Sign out everywhere.", "microsoftsignin") },
  other: { name: "Another email service", questions: [
    { ask: "Do you recognize every device?", yes: "Yes, they're all mine",
      look: [step("Sign in to your email on its website, the way you usually do."), step("Open Settings or Account, then look for Security, Devices or Recent activity.")],
      fix: [step("Sign out each device you don't know. If there's a button to sign out everywhere, use that.")] },
    { ask: "Are the recovery phone and email yours?", yes: "Yes, both are mine",
      look: [step("On the same pages, look for Recovery or Contact information.")],
      fix: [step("Add your own first, then remove any that aren't yours.")] },
    { ask: "Is your mail going only to you?", yes: "Yes, nothing strange there",
      look: [step("In your mail settings, look for Forwarding, and for Filters or Rules."), step("Look for any you didn't make, above all ones that forward or delete messages.")],
      fix: [step("Turn off forwarding, delete the filters you didn't make, and save.")] },
    { ask: "Do you recognize every connected app?", yes: "Yes, I know them all",
      look: [step("Look for Connected apps, App passwords or Third-party access. Some services don't have this. If you can't find it, carry on.")],
      fix: [step("Remove each one you don't know or no longer use.")] },
  ], lock: [
    step("Under Security, choose a new password. Four unrelated words work well."),
    step("Write it on the same paper as your Bitwarden password, then save it in Bitwarden too."),
    step("Look for two-step login, also called two-factor or 2-step verification, and turn it on. Choose an authenticator app or a passkey if it offers one."),
    step("If it gives you backup codes, copy them onto the paper."),
  ], leave: step("Look for a button to sign out of all devices, and use it.") },
};
let mail = "gmail", wrong = false;

function openAccounts() {
  say("");
  const pick = el("fieldset", "browsers");
  pick.append(el("legend", "", "Which email do you use most?"));
  for (const id in MAIL) {
    const label = el("label"), r = el("input");
    r.type = "radio";
    r.name = "mail";
    r.checked = id === mail;
    r.onchange = () => { mail = id; };
    label.append(r, el("span", "", MAIL[id].name));
    pick.append(label);
  }
  next("Start with my email", () => { wrong = false; askMail(0); });
  draw("Protect your big accounts", "Whoever gets into your email can reset almost every other password, so we start there. There are four quick questions, then a second lock.",
    home, ["next", "back", "close"],
    group("Your email", "This app can't see your email and never asks for its password. You look, and you answer.", pick),
    plainButton("My email is done. Show me the others", drawOthers));
}

function askMail(i) {
  say("");
  const all = MAIL[mail].questions, q = all[i];
  const onward = () => (i + 1 < all.length ? askMail(i + 1) : drawLock());
  next(q.yes, onward);
  const no = plainButton("No, or I'm not sure", () => {
    wrong = true;
    const fix = group("Sort it out", "", stepList(q.fix));
    no.replaceWith(fix);
    next("I've sorted it out", onward);
    fix.scrollIntoView({ block: "nearest" });
  });
  draw(q.ask, "Question " + (i + 1) + " of " + all.length + ", about your email.",
    () => (i ? askMail(i - 1) : openAccounts()), ["next", "back", "close"],
    group("Look here", "", stepList(q.look)), no);
}

function drawLock() {
  say("");
  const m = MAIL[mail], sure = el("div");
  sure.append(
    tick("mailpassword", "My email has its own password, and it's on paper", "You don't use it anywhere else.", false),
    tick("mailtwostep", "Two-step login is on", "Your email now wants more than a password.", false),
    tick("mailcodes", "I have a second way in", "Such as backup codes on the paper, or a recovery phone that's yours.", false));
  next("Next: your other big accounts", () => { done.add("accounts"); drawOthers(); });
  draw("Put a second lock on your email", wrong
    ? "Something didn't look right, so do this today. A new password shuts out anyone who knew the old one."
    : "You checked the places where an intruder would show. A second lock helps keep it that way.",
    () => askMail(m.questions.length - 1), ["next", "back", "close"],
    group("New password and two-step login", "Do these in order, so you can't lock yourself out.", stepList(wrong ? [...m.lock, m.leave] : m.lock)),
    group("Before you go on", "Tick each one when it's true.", sure),
    plainButton("Skip for now", drawOthers));
  waitForAll(sure);
}

function drawOthers() {
  say("");
  const list = [group("Your bank", "", stepList([
    step("Type your bank's address yourself, or use its app. Don't search for it, because scammers buy ads that look like banks."),
    step("Under Security or Profile, choose a new password and let Bitwarden make it."),
    step("Turn on two-step login. If text messages are all it offers, that's still much better than nothing."),
    step("Turn on alerts for payments, so you hear about a strange one straight away."),
  ]))];
  list.push(fold("Apple, if you have an iPhone, iPad or Mac", stepList([
    step("Open Apple's account page. Check Devices, and remove any you don't recognize.", "apple"),
    step("Under Sign-In and Security, check that every email address and phone number is yours."),
    step("Change the password if you've used it anywhere else, and check that two-factor authentication is on."),
  ])));
  if (mail !== "gmail") list.push(fold("Google, if you have an Android phone or use YouTube", stepList([
    step("Check the devices, and sign out any you don't recognize.", "googledevices"),
    step("Change the password if you've used it anywhere else.", "googlepassword"),
    step("Turn on 2-Step Verification, and copy a few backup codes onto your paper.", "googletwostep"),
  ])));
  if (mail !== "outlook") list.push(fold("Microsoft, if you use it to sign in to this computer", stepList([
    step("Check the ways to sign in, and remove any that aren't yours. Turn on two-step verification on the same page, and copy the recovery code onto your paper.", "microsoftsignin"),
    step("Change the password if you've used it anywhere else.", "microsoftpassword"),
  ])));
  next("Next: protect this computer", openComputer);
  draw("Now your other big accounts", "Start with your bank. Do the others if you use them. Everything else can wait for your to-do list.",
    openAccounts, ["next", "back", "close"], ...list);
}
