"use strict";
// Protecting the computer: things that may not belong, Windows' own protection, and what Windows collects.
const kept = new Set();

function asking(f) {
  const steps = el("div");
  steps.hidden = true;
  steps.append(el("p", "about", "Here's how to remove it:"), stepList(f.steps));
  const rows = f.items.filter((i) => !kept.has(f.id + i)).map((item) => {
    const row = el("div", "ask"), answer = el("p", "reason");
    answer.setAttribute("role", "status");
    const yes = plainButton("Yes, keep it", () => { kept.add(f.id + item); yes.remove(); no.remove(); answer.textContent = "You're keeping this."; });
    const no = plainButton("No", () => { no.remove(); steps.hidden = false; answer.textContent = "Follow the steps below to remove it."; });
    yes.setAttribute("aria-label", "Yes, keep " + item);
    no.setAttribute("aria-label", "No, I don't want " + item);
    row.append(el("strong", "", item), yes, no, answer);
    return row;
  });
  return group(f.title, f.why + " Did you mean to have this?", ...rows, steps);
}

async function openComputer() {
  working("Looking at this computer", "This takes about 15 seconds at most. Nothing is being changed.");
  let all;
  try { all = await call("computer_check"); } catch (e) { home(); return say("Reason: " + e); }
  const asks = (f) => f.status === "attention" && f.items.length;
  const parts = all.filter((f) => asks(f) && f.items.some((i) => !kept.has(f.id + i))).map(asking);
  const todo = all.filter((f) => f.status === "attention" && !asks(f));
  if (todo.length) {
    const s = section("Windows' own protection", todo);
    todo.forEach((f, i) => {
      if (f.id === "firewall") s.children[i + 1].lastChild.append(plainButton("Turn on the firewall", firewall));
    });
    parts.push(s);
  }
  const unsure = all.filter((f) => f.status === "unknown"), fine = all.filter((f) => f.status === "good");
  if (unsure.length) parts.push(section("We couldn't check", unsure));
  parts.push(fold("Stop alerts from websites in Firefox", stepList([
    step("Open Firefox. Click the three lines at the top right, then Settings, and Privacy & Security.", "firefox"),
    step("Under Permissions, beside Notifications, press Settings. Remove any site you don't want, then save."),
  ])));
  if (fine.length) parts.push(fold("Already good (" + fine.length + ")", ...fine.map(row)));
  const some = parts.length > (fine.length ? 2 : 1);
  if (some) parts.push(plainButton("Look again", openComputer));
  next("Next: turn down tracking", () => { done.add("computer"); openQuiet(); });
  draw(some ? "A few things to look at" : "This computer looks good", some
    ? "Go through them from the top. When you've fixed something, press Look again at the bottom."
    : "We found nothing to fix in what we checked.", home, ["next", "back", "close"], ...parts);
}

async function firewall() {
  working("Turning on the firewall", PERMISSION);
  let problem = "";
  try { await call("firewall_on"); } catch (e) { problem = String(e); }
  await openComputer();
  say(problem || "The firewall is on.");
}

function boxes(id, offers, on) {
  const box = el("div");
  box.id = id;
  box.append(...offers.map((o) => choice(o, on ?? o.ticked)));
  return box;
}

async function openQuiet(headline, summary) {
  let q;
  try { q = await call("quiet_setup"); } catch (e) { home(); return say("Reason: " + e); }
  const by = (...s) => q.offers.filter((o) => s.includes(o.state));
  const ready = by("ready"), ours = by("ours"), rest = by("already", "managed", "unknown");
  const main = ready.filter((o) => o.for_everyone), some = ready.filter((o) => !o.for_everyone);
  const parts = [];
  if (q.problem) parts.push(group("Not now", q.problem));
  if (main.length) parts.push(group("Turn these down", "Untick any you want to keep. You can undo them later.", boxes("quiet-main", main)));
  if (some.length) parts.push(group("Only if you don't use them", "Tick the ones you can do without.", boxes("quiet-some", some)));
  if (q.by_hand.length) parts.push(group("Do these yourself in Settings", "", stepList(q.by_hand)));
  parts.push(fold("Is this a new laptop with \"Copilot+ PC\" on the box?", el("p", "about",
    "Those can keep pictures of everything on your screen, in a feature called Recall. It's off unless you turned it on. To check, open Settings, Privacy & security, then Recall & snapshots. Deleting the saved pictures can't be undone.")));
  if (ours.length) parts.push(group("Turned down by this app", "Undoing puts the settings back as they were.", boxes("quiet-ours", ours, true),
    plainButton("Put back the ticked ones", () => changeQuiet(false, ticked("quiet-ours")))));
  if (rest.length) {
    const list = el("div");
    for (const o of rest) {
      const r = el("div", "finding"), body = el("div");
      body.append(el("h3", "", o.title), el("p", "", o.note));
      r.append(mark(o.state === "unknown" ? "unknown" : "good"), body);
      list.append(r);
    }
    parts.push(group("Left as it is", "", list));
  }
  if (ready.length) parts.push(plainButton("Skip for now", openFinish));
  next("Next: finish", openFinish);
  draw(headline || "Turn down Windows tracking", summary || "Windows collects less about you after this. It won't stop hackers, and Windows still sends Microsoft the basic reports it needs.",
    openComputer, [...(ready.length ? ["apply"] : ["next"]), "back", "close"], ...parts);
  $("apply").textContent = "Turn down the ticked ones";
  $("apply").className = "primary";
  const chosen = () => [...ticked("quiet-main"), ...ticked("quiet-some")];
  $("apply").onclick = () => changeQuiet(true, chosen());
  const count = () => { $("apply").disabled = !chosen().length; };
  $("results").onchange = count;
  count();
}

async function changeQuiet(down, items) {
  if (!items.length) return say("Tick at least one first.");
  working(down ? "Turning down tracking" : "Putting it back", PERMISSION);
  let problem = "";
  try { await call("quiet_change", { down, items }); } catch (e) { problem = String(e); }
  if (problem) return openQuiet("That didn't fully work", problem);
  await openQuiet(down ? "Tracking is turned down" : "Put back", down
    ? "Some of this starts after you restart the computer. Settings and Edge may now say \"managed by your organization\". That's this app. Nobody is watching you."
    : "The earlier settings are back. Some need a restart.");
  if (down) buttons("next", "back", "close");
}
