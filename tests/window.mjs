// Presses the real buttons in the real window and saves pictures of it.
import { writeFileSync, mkdirSync } from "node:fs";
mkdirSync("results", { recursive: true });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

let target;
for (let i = 0; i < 25 && !target; i++) {
  await wait(1000);
  try { target = (await (await fetch("http://127.0.0.1:9222/json")).json()).find((t) => t.type === "page"); } catch {}
}
if (!target) throw new Error("the window never opened");
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const waiting = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); };
const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const run = async (expression) => {
  const { result } = await send("Runtime.evaluate", { expression, awaitPromise: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
};
const picture = async (name) => writeFileSync(`results/${name}.png`, Buffer.from((await send("Page.captureScreenshot")).result.data, "base64"));

for (let i = 0; i < 20 && !(await run("!!document.getElementById('check')?.onclick")); i++) await wait(500);
await picture("1-start");
await run("document.getElementById('check').click()");
await wait(300);
await picture("2-checking");
const began = Date.now();
while (await run("document.getElementById('check').disabled")) {
  if (Date.now() - began > 25000) throw new Error("the check never finished");
  await wait(200);
}
console.log(`Finished after ${((Date.now() - began) / 1000).toFixed(1)} seconds`);
await picture("3-results");
const shown = await run("[...document.querySelectorAll('.finding h3')].map(h => h.textContent).join('\\n')");
console.log(shown);
if (shown.split("\n").length !== 10) throw new Error("expected 10 results");
const refused = await run("window.__TAURI__.core.invoke('open_page', { page: 'calc.exe' }).then(() => 'opened', () => 'refused')");
if (refused !== "refused") throw new Error("the window could open something not on the list");
await run("document.getElementById('close').click()").catch(() => {});
process.exit(0);
