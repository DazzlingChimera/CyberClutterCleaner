"use strict";
// Step 5: things that may not belong, Windows' own protection, and what Windows collects.
const kept = new Set();
// These can end in a restart, which closes this app, so they come last.
const RESTART = ["updates", "windows-version"];

async function openComputer() {
  working("Looking at this computer", "This takes about 15 seconds at most. Nothing is being changed.");
  let all;
  try { all = await call("computer_check"); } catch (e) {
    return show({ title: "We couldn't look at this computer", text: "Nothing has been changed.", yes: "Try again", go: openComputer, other: ["Skip this", () => openQuiet()], say: "Reason: " + e });
  }
  const jobs = [], asks = (f) => f.status === "attention" && f.items.length;
  for (const f of all.filter(asks)) for (const item of f.items) if (!kept.has(f.id + item)) jobs.push((go) => askAbout(f, item, go));
  for (const f of all.filter((f) => f.status !== "good" && !asks(f) && !RESTART.includes(f.id))) jobs.push((go) => fix(f, go));
  jobs.push(alertsInFirefox, (go) => openQuiet(go));
  for (const f of all.filter((f) => f.status !== "good" && RESTART.includes(f.id))) jobs.push((go) => fix(f, go));
  run(jobs, 0);
}

// Each job draws its own screens and is told where to go next, and where Back leads.
function run(jobs, i) {
  if (i === jobs.length) return finishPart();
  jobs[i]({ next: () => run(jobs, i + 1), back: i ? () => run(jobs, i - 1) : undefined, span: [i / jobs.length, (i + 1) / jobs.length] });
}

function askAbout(f, item, { next, back, span }) {
  progress(span[0]);
  const again = () => askAbout(f, item, { next, back, span });
  const steps = f.steps.map((s) => ({ title: "Remove " + item, text: s.text, page: s.page }));
  show({ title: "Did you mean to have this?", text: item, body: [el("p", "soft", f.why)], back,
    yes: "Yes, keep it", go: () => { kept.add(f.id + item); next(); }, other: ["No", () => (steps.length ? walk(steps, { before: again, after: next, span }) : next())] });
}

function fix(f, { next, back, span }) {
  const again = () => fix(f, { next, back, span });
  const steps = f.steps.map((s) => ({ title: f.title, text: s.text, page: s.page }));
  const firewall = f.id === "firewall" && f.status === "attention", restart = RESTART.includes(f.id);
  progress(span[0]);
  show({ title: f.title, text: [f.why, f.if_skipped].filter(Boolean).join(" "), back,
    body: [...(f.detail ? [el("p", "soft", "Reason: " + f.detail)] : []),
      ...(restart ? [el("p", "soft", "If this restarts the computer, open this app again afterwards to carry on.")] : [])],
    yes: firewall ? "Turn on the firewall" : steps.length ? "Show me how" : "Next",
    go: firewall ? () => firewallOn(next, again) : () => (steps.length ? walk(steps, { before: again, after: next, span }) : next()),
    other: steps.length ? ["Skip this", next] : undefined });
}

async function firewallOn(next, back) {
  working("Turning on the firewall", PERMISSION);
  try { await call("firewall_on"); } catch (e) { back(); return say(String(e)); }
  show({ title: "The firewall is on", text: "It blocks strangers on the same network from connecting to your computer.", go: next });
}

function alertsInFirefox({ next, back, span }) {
  progress(span[0]);
  const again = () => alertsInFirefox({ next, back, span });
  show({ title: "Does Firefox show pop-ups from websites?", text: "They appear in the corner of the screen. Many are ads or fake virus warnings.", back,
    yes: "No, it doesn't", go: next, other: ["Yes, stop them", () => walk([
      { title: "Open Firefox's settings", text: "Click the three lines at the top right, then Settings, and Privacy & Security.", page: "firefox" },
      { title: "Remove the websites", text: "Under Permissions, beside Notifications, press Settings. Remove any site you don't want, then save." },
    ], { before: again, after: next, span })] });
}

async function openQuiet({ next = finishPart, back, span = [.8, .95] } = {}, note = "") {
  const again = (text) => openQuiet({ next, back, span }, text);
  let q;
  working("Looking at what Windows collects", "This takes a moment.");
  progress(span[0]);
  try { q = await call("quiet_setup"); } catch (e) {
    return show({ title: "We couldn't look at Windows' settings", text: "Nothing has been changed.", back, yes: "Next", go: next, say: "Reason: " + e });
  }
  const by = (...s) => q.offers.filter((o) => s.includes(o.state)), ready = by("ready"), ours = by("ours"), rest = by("already", "managed", "unknown");
  const main = ready.filter((o) => o.for_everyone), some = ready.filter((o) => !o.for_everyone), body = [];
  const onward = () => byHand(q.by_hand, { next, back: () => again(), span });
  const picked = () => [...ticked("quiet-main"), ...ticked("quiet-some")];
  if (ready.length) {
    const list = el("div"), choices = [];
    if (main.length) choices.push(boxes("quiet-main", main));
    if (some.length) choices.push(el("p", "soft", "Tick these only if you don't use them:"), boxes("quiet-some", some));
    body.push(list, fold("Choose what to turn down", ...choices));
    queueMicrotask(() => {
      const fill = () => list.replaceChildren(bullets(ready.filter((o) => picked().includes(o.item)).map((o) => o.title)));
      $("body").onchange = fill;
      fill();
    });
  }
  if (ours.length) body.push(fold("Turned down by this app", boxes("quiet-ours", ours, true),
    button("Put back the ticked ones", () => changeQuiet(false, ticked("quiet-ours"), again, onward))));
  if (rest.length) body.push(fold("Left as it is", bullets(rest.map((o) => o.title + ". " + o.note))));
  show({ title: main.length || some.length ? "Turn down Windows tracking" : "Windows tracking is turned down", back, body, say: note,
    text: q.problem || (ready.length ? "Windows will collect less about you. It still sends Microsoft the basic reports it needs, and this doesn't stop hackers. We'll turn down:" : "There's nothing left to change here."),
    yes: ready.length ? "Turn these down" : "Next", go: ready.length ? () => changeQuiet(true, picked(), again, onward) : onward,
    other: ready.length ? ["Skip this", onward] : undefined });
}

async function changeQuiet(down, items, again, onward) {
  if (!items.length) return say("Tick at least one first.");
  working(down ? "Turning down tracking" : "Putting it back", PERMISSION);
  try { await call("quiet_change", { down, items }); } catch (e) { return again(String(e)); }
  if (!down) return again("The earlier settings are back. Some need a restart.");
  show({ title: "Tracking is turned down", text: "Some of this starts after you restart the computer. Settings and Edge may now say \"managed by your organization\". That's this app. Nobody is watching you.", go: onward });
}

function byHand(steps, { next, back, span }) {
  const list = steps.map((s) => ({ title: "One for you to do", text: s.text, page: s.page, other: ["Skip this", (onward) => onward()] }));
  list.push({ title: "Does your laptop say \"Copilot+ PC\"?", text: "Look for it on the box or a sticker. Those can keep pictures of everything on your screen, in a feature called Recall. It's off unless you turned it on.",
    yes: "No, or I don't know", other: ["Yes", () => show({ title: "Check that Recall is off", text: "Open Privacy & security, then Recall & snapshots. Deleting the saved pictures can't be undone.", page: "privacy", go: next, back: () => last(list, options) })] });
  const options = { before: back, after: next, span };
  walk(list, options);
}
