"use strict";
// Step 4, the big accounts: is anyone else in the email, then a new password and a second lock.
// The app can't see any account. The person looks and answers, so it never says an account is safe.
const step = (text, page, yes) => ({ text, page, yes });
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
    step("Write it on the same paper as your Bitwarden password, then save it in Bitwarden too.", undefined, "It's on paper"),
    step("Open 2-Step Verification and turn it on. Add your authenticator app, or a passkey if you'd rather use your fingerprint or PIN.", "googletwostep", "It's on"),
    step("On the same page, choose Backup codes and copy a few onto the paper. They let you in if you lose your phone.", undefined, "I have a second way in"),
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
    step("Write it on the same paper as your Bitwarden password, then save it in Bitwarden too.", undefined, "It's on paper"),
    step("Open how you sign in, choose Add a new way to sign in or verify, and add your authenticator app or a passkey. Then turn on Two-step verification further down.", "microsoftsignin", "It's on"),
    step("It gives you a recovery code. Copy it onto the paper. It lets you in if you lose your phone.", undefined, "I have a second way in"),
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
    step("Write it on the same paper as your Bitwarden password, then save it in Bitwarden too.", undefined, "It's on paper"),
    step("Look for two-step login, also called two-factor or 2-step verification, and turn it on. Choose an authenticator app or a passkey if it offers one.", undefined, "It's on"),
    step("If it gives you backup codes, copy them onto the paper. If not, check that the recovery phone or email there is yours.", undefined, "I have a second way in"),
  ], leave: step("Look for a button to sign out of all devices, and use it.") },
};
const BANK = [
  { title: "Open your bank", text: "Type its address yourself, or use its app. Don't search for it, because scammers buy ads that look like banks." },
  { title: "Change your bank password", text: "Look under Security or Profile, choose a new password and let your password manager make it.", yes: "It's changed" },
  { title: "Turn on two-step login", text: "It asks for a code as well as your password. If text messages are all your bank offers, that's still much better than nothing.", yes: "It's on" },
  { title: "Turn on payment alerts", text: "Then you hear about a strange payment straight away." },
];
const MORE = {
  apple: ["Do you use an iPhone, iPad or Mac?", "Your Apple account", [
    step("Check Devices, and remove any you don't recognize.", "apple"),
    step("Under Sign-In and Security, check that every email address and phone number is yours."),
    step("Change the password if you've used it anywhere else, and check that two-factor authentication is on."),
  ]],
  gmail: ["Do you use an Android phone, or YouTube?", "Your Google account", [
    step("Check the devices, and sign out any you don't recognize.", "googledevices"),
    step("Change the password if you've used it anywhere else.", "googlepassword"),
    step("Turn on 2-Step Verification, and copy a few backup codes onto your paper.", "googletwostep"),
  ]],
  outlook: ["Do you sign in to this computer with a Microsoft account?", "Your Microsoft account", [
    step("Check the ways to sign in, and remove any that aren't yours. Turn on two-step verification on the same page, and copy the recovery code onto your paper.", "microsoftsignin"),
    step("Change the password if you've used it anywhere else.", "microsoftpassword"),
  ]],
};
let mail = "gmail", wrong = false;
const titled = (title, steps) => steps.map((s) => ({ title, ...s }));

function openAccounts() {
  progress(.03);
  const pick = el("div", "answers");
  for (const id in MAIL) pick.append(button(MAIL[id].name, () => { mail = id; wrong = false; askMail(0); }));
  show({ title: "Which email do you use most?", text: "Whoever gets into your email can reset almost every other password, so we start there. This app can't see your email and never asks for its password. You look, and you answer.",
    body: [pick], other: ["My email is done already", () => bank(openAccounts)] });
}

function askMail(i, end) {
  const all = MAIL[mail].questions, q = all[i], span = [.05 + .1 * i, .15 + .1 * i];
  const onward = () => (i + 1 < all.length ? askMail(i + 1) : lockMail());
  const list = titled(q.ask, q.look);
  const options = { before: i ? () => askMail(i - 1, true) : openAccounts, span, after: onward };
  Object.assign(list[list.length - 1], { yes: q.yes, other: ["No, or I'm not sure", () => {
    wrong = true;
    const fix = titled("Let's sort it out", q.fix);
    fix[fix.length - 1].yes = "I've sorted it out";
    walk(fix, { before: () => last(list, options), span, after: onward });
  }] });
  if (end) last(list, options); else walk(list, options);
}

function lockMail() {
  const m = MAIL[mail], list = [
    { title: "Put a second lock on your email", text: wrong ? "Something didn't look right, so do this today. A new password shuts out anyone who knew the old one."
      : "You checked the places where an intruder would show. A new password and a second lock help keep it that way.", other: ["Skip for now", () => bank(lockMail)] },
    ...titled("Put a second lock on your email", wrong ? [...m.lock, m.leave] : m.lock)];
  const options = { before: () => askMail(m.questions.length - 1, true), span: [.45, .7], after: () => bank(() => last(list, options)) };
  walk(list, options);
}

function bank(before) {
  const options = { before, span: [.7, .8], after: () => more(Object.keys(MORE).filter((id) => id !== mail), 0, () => last(BANK, options)) };
  walk(BANK, options);
}

function more(ids, i, before) {
  if (i === ids.length) return finishPart();
  const [ask, title, steps] = MORE[ids[i]], span = [.8 + .1 * i, .9 + .1 * i], again = () => more(ids, i, before);
  const onward = () => more(ids, i + 1, again);
  progress(span[0]);
  show({ title: ask, text: "Then that account is worth a quick look too.", back: before, yes: "Yes", go: () => walk(titled(title, steps), { before: again, span, after: onward }), other: ["No", onward] });
}
