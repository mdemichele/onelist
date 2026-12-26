import init, { Session } from "./pkg/onelist_engine.js";

const $ = (id) => document.getElementById(id);
const num = (n) => n.toLocaleString("en-US");
const count = (n, one, many = one + "s") => `${num(n)} ${n === 1 ? one : many}`;
const REVIEW = 1;
const HOUSEHOLD = 2;
const PAGE = 40;
const ROLES = [
  ["full", "Full name"], ["first", "First name"], ["last", "Last name"],
  ["email", "Email"], ["phone", "Phone"], ["address", "Street address"],
];
const FIELDS = ["First", "Last", "Email", "Phone", "Address"];
const TOP = [3, 2, 2, 1, 2]; // the "same" level for each field

const ready = init();
let files = [null, null]; // {name, text}
let session = null;
let lists = [];
let pairs = [];
let notices = [];
let decisions = new Map(); // pair index -> same person?
let skipped = new Set();
let history = [];
let tab = REVIEW;
let shown = PAGE;

/** Small element builder. Text always goes in as text, so list contents can't run as code. */
function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "class") e.className = v;
    else e.setAttribute(k, v);
  }
  e.append(...kids);
  return e;
}

function show(step) {
  for (const s of ["start", "columns", "review", "done"]) $(s).hidden = s !== step;
  for (const li of $("steps").children) {
    if (li.dataset.step === step) li.setAttribute("aria-current", "step");
    else li.removeAttribute("aria-current");
  }
  fail("");
  scrollTo(0, 0);
}

function fail(message) {
  $("error").textContent = message;
  $("error").hidden = !message;
  if (message) $("error").scrollIntoView({ block: "center" });
}

async function busy(button, label, work) {
  const old = button.textContent;
  button.textContent = label;
  button.disabled = true;
  // Let the label paint before the engine takes over.
  await new Promise((r) => setTimeout(r, 40));
  try {
    await work();
  } catch (e) {
    console.error(e);
    fail(e instanceof WebAssembly.RuntimeError
      ? "These lists are too big or unusual for the browser to handle. Try smaller files."
      : e.message || String(e));
  } finally {
    button.textContent = old;
    button.disabled = false;
  }
}

/* ---------- Add lists ---------- */

async function readFile(slot, file) {
  fail("");
  if (/\.(xlsx?|numbers|ods)$/i.test(file.name)) {
    fail(`${file.name} is a spreadsheet file. Open it, save or export it as CSV, then add the CSV here.`);
    return;
  }
  const bytes = await file.arrayBuffer();
  let text;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    text = new TextDecoder("windows-1252").decode(bytes); // older Excel exports
  }
  setFile(slot, { name: file.name, text });
}

function setFile(slot, f) {
  files[slot] = f;
  const id = "AB"[slot];
  $("info" + id).textContent = f.name;
  $("drop" + id).classList.add("full");
  $("toColumns").disabled = !files.some(Boolean);
}

for (const [slot, id] of [[0, "A"], [1, "B"]]) {
  const drop = $("drop" + id);
  $("file" + id).addEventListener("change", (e) => {
    if (e.target.files[0]) readFile(slot, e.target.files[0]);
    e.target.value = "";
  });
  drop.addEventListener("dragover", (e) => { e.preventDefault(); drop.classList.add("over"); });
  drop.addEventListener("dragleave", () => drop.classList.remove("over"));
  drop.addEventListener("drop", (e) => {
    e.preventDefault();
    drop.classList.remove("over");
    if (e.dataTransfer.files[0]) readFile(slot, e.dataTransfer.files[0]);
  });
}

async function getSample(name) {
  const inline = document.getElementById("sample-" + name); // used by the single-file build
  if (inline) return inline.textContent;
  const r = await fetch(`sample/${name}.csv`);
  if (!r.ok) throw new Error("The sample lists couldn’t be loaded. Check your connection and try again.");
  return r.text();
}

$("sample").addEventListener("click", (e) => busy(e.target, "Loading", async () => {
  setFile(0, { name: "donors.csv", text: await getSample("donors") });
  setFile(1, { name: "volunteers.csv", text: await getSample("volunteers") });
  await openColumns();
}));
$("toColumns").addEventListener("click", (e) => busy(e.target, "Reading", openColumns));

function shortName(name, taken) {
  const base = name.replace(/\.[^.]+$/, "") || name;
  return base === taken ? `${base} (2)` : base;
}

async function openColumns() {
  await ready;
  session?.free();
  session = new Session();
  lists = [];
  for (const f of files.filter(Boolean)) {
    const name = shortName(f.name, lists[0]?.name);
    lists.push({ name, ...JSON.parse(session.load(name, f.text)) });
  }
  drawColumns();
  show("columns");
}

/* ---------- Match columns ---------- */

function drawColumns() {
  const cls = (i) => "ab"[i];
  const head = el("tr", {}, el("td"), ...lists.map((l, i) => el("th", { class: cls(i), scope: "col" }, `${l.name}, ${count(l.rows, "row")}`)));
  const body = ROLES.map(([key, label]) => el("tr", {}, el("th", { scope: "row" }, label), ...lists.map((l, i) => {
    const eg = el("span", { class: "eg" });
    const pick = el("select", { "aria-label": `${label} in ${l.name}` }, el("option", { value: "" }, "Not in this list"),
      ...l.headers.map((h, c) => el("option", { value: c }, h)));
    const sync = () => {
      const c = l.map[key];
      pick.value = c ?? "";
      eg.textContent = c == null ? "" : l.samples[c] ? `Example: ${l.samples[c]}` : "This column is empty";
    };
    l.sync = { ...l.sync, [key]: sync };
    pick.addEventListener("change", () => {
      const c = pick.value === "" ? null : +pick.value;
      // A column has one job, and a full name replaces first and last.
      if (c != null) for (const k in l.map) if (l.map[k] === c) l.map[k] = null;
      l.map[key] = c;
      if (c != null && key === "full") l.map.first = l.map.last = null;
      if (c != null && (key === "first" || key === "last")) l.map.full = null;
      Object.values(l.sync).forEach((f) => f());
    });
    sync();
    return el("td", { class: cls(i), "data-list": l.name }, pick, eg);
  })));
  $("mapping").replaceChildren(el("table", { class: "map" }, el("thead", {}, head), el("tbody", {}, ...body)));
}

$("find").addEventListener("click", (e) => busy(e.target, "Finding duplicates", async () => {
  const out = JSON.parse(session.run(JSON.stringify(lists.map((l) => l.map))));
  pairs = out.pairs.map(([a, b, p, bucket, levels], i) => ({ i, a, b, p, bucket, levels }));
  notices = out.notices;
  decisions = new Map();
  skipped = new Set();
  history = [];
  openTab(inBucket(REVIEW).length || !pairs.length ? REVIEW : 0);
  show("review");
  $("reviewTitle").focus();
}));

/* ---------- Review ---------- */

$("toMapping").addEventListener("click", () => {
  if (decisions.size && !confirm("Changing columns starts the review again. Your decisions so far will be lost.")) return;
  show("columns");
});

const inBucket = (b) => pairs.filter((p) => p.bucket === b);
const waiting = () => inBucket(REVIEW).filter((p) => !decisions.has(p.i));
const cache = new Map();
function record(i) {
  if (!cache.has(i)) cache.set(i, JSON.parse(session.record(i)));
  return cache.get(i);
}
const fullName = (r) => [r.v[0], r.v[1]].filter(Boolean).join(" ") || "No name";

function openTab(b) {
  tab = b;
  shown = PAGE;
  cache.clear();
  drawReview();
}
for (const b of [0, 1, 2]) {
  $("tab" + b).addEventListener("click", () => openTab(b));
}
document.querySelector(".tabs").addEventListener("keydown", (e) => {
  if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
  const order = [...e.currentTarget.children];
  const next = order[(order.indexOf(document.activeElement) + (e.key === "ArrowRight" ? 1 : -1) + order.length) % order.length];
  openTab(+next.dataset.bucket);
  next.focus();
});

function drawReview() {
  const [auto, ask, home] = [0, REVIEW, HOUSEHOLD].map((b) => inBucket(b).length);
  $("reviewTitle").textContent = !pairs.length ? "No duplicates found"
    : ask ? `${count(ask, "pair needs", "pairs need")} your decision` : "Everything is sorted";
  $("reviewLead").textContent = !pairs.length
    ? "Nobody appears twice. If that seems wrong, start over and check that the columns are matched correctly."
    : `${count(auto, "pair was", "pairs were")} clear enough to combine automatically.${home ? ` ${count(home, "pair looks", "pairs look")} like relatives who share a home, so they stay separate.` : ""}`;
  $("notices").replaceChildren(...notices.map((n) => el("p", {}, n)));
  const left = waiting().length;
  $("tab1").textContent = `To review (${num(left)})`;
  $("tab0").textContent = `Combined (${num(auto)})`;
  $("tab2").textContent = `Same household (${num(home)})`;
  for (const b of [0, 1, 2]) {
    const on = b === tab;
    $("tab" + b).setAttribute("aria-selected", on);
    $("tab" + b).tabIndex = on ? 0 : -1;
  }
  $("panel").setAttribute("aria-labelledby", "tab" + tab);
  $("finishNote").textContent = left ? `${count(left, "pair")} not reviewed. They’ll stay as separate people.` : "Nothing left to review.";
  if (tab === REVIEW) drawCard(); else drawRows();
}

/** Next undecided pair: likeliest first, skipped ones at the end. */
const current = () => { const w = waiting(); return w.find((p) => !skipped.has(p.i)) ?? w[0]; };

function verdict(field, level, a, b) {
  if (level < 0) return a && b ? ["Not compared", "missing"] : ["Missing", "missing"];
  if (level === 0) return ["Different", "differs"];
  if (level < TOP[field]) return ["Close", "close"];
  return [field === 0 && a.toLowerCase() !== b.toLowerCase() ? "Same name" : "Same", "same"];
}

function drawCard() {
  const p = current();
  const undo = history.length ? el("button", { class: "quiet", onclick: undoLast }, "Undo last") : "";
  if (!p) {
    $("panel").replaceChildren(
      el("p", {}, inBucket(REVIEW).length ? "You’ve been through every pair. Create your clean list when you’re ready." : "There are no uncertain pairs. Create your clean list when you’re ready."),
      el("div", { class: "choices" }, undo));
    return;
  }
  const [x, y] = [record(p.a), record(p.b)];
  const side = (r) => (r.t === 0 ? "a" : "b");
  const cell = (r, v) => (v ? el("td", { class: side(r) }, v) : el("td", { class: side(r) + " none" }, "Blank"));
  const total = inBucket(REVIEW).length;
  $("panel").replaceChildren(
    el("p", { class: "progress" }, `Pair ${num(total - waiting().length + 1)} of ${num(total)}, likeliest first`),
    el("table", { class: "pair" },
      el("colgroup", {}, el("col", { class: "k" }), el("col"), el("col"), el("col", { class: "r" })),
      el("thead", {}, el("tr", {}, el("td"), ...[x, y].map((r) => el("th", { scope: "col", class: side(r) }, r.list, el("small", {}, `Line ${r.line}`))), el("td"))),
      el("tbody", {}, ...FIELDS.map((f, i) => {
        if (!x.v[i] && !y.v[i]) return "";
        const [word, c] = verdict(i, p.levels[i], x.v[i], y.v[i]);
        return el("tr", {}, el("th", { scope: "row" }, f), cell(x, x.v[i]), cell(y, y.v[i]), el("td", { class: "verdict " + c }, word));
      }))),
    el("div", { class: "choices" },
      el("button", { class: "primary", id: "yes", "aria-keyshortcuts": "s", onclick: () => decide(p, true) }, "Same person"),
      el("button", { "aria-keyshortcuts": "d", onclick: () => decide(p, false) }, "Different people"),
      el("button", { class: "quiet", onclick: () => decide(p, null) }, "Skip for now"), undo),
    el("p", { class: "hint" }, "Keyboard: S for same, D for different, U to undo."));
}

function decide(p, same) {
  const focused = $("panel").contains(document.activeElement);
  history.push({ i: p.i, skippedBefore: new Set(skipped) });
  if (same == null) {
    // Once everything left has been skipped, go round again.
    if (waiting().every((q) => q.i === p.i || skipped.has(q.i))) skipped = new Set();
    skipped.add(p.i);
  } else decisions.set(p.i, same);
  $("live").textContent = same == null ? "Skipped" : same ? "Marked as the same person" : "Marked as different people";
  drawReview();
  if (focused) ($("yes") ?? $("finish")).focus();
}

function undoLast() {
  const h = history.pop();
  if (!h) return;
  decisions.delete(h.i);
  skipped = h.skippedBefore;
  skipped.delete(h.i);
  $("live").textContent = "Undone";
  drawReview();
  $("yes")?.focus();
}

document.addEventListener("keydown", (e) => {
  if ($("review").hidden || tab !== REVIEW || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
  const k = e.key.toLowerCase();
  if (k === "u") return undoLast();
  const p = current();
  if (p && k === "s") decide(p, true);
  if (p && k === "d") decide(p, false);
});

function drawRows() {
  const all = inBucket(tab);
  const auto = tab === 0;
  const intro = auto
    ? "These pairs will become one person. Choose “Keep separate” if any are wrong."
    : "Same home, but different first names or a different Jr. or Sr. They stay separate and share a household number in your clean list.";
  if (!all.length) {
    $("panel").replaceChildren(el("p", {}, auto ? "Nothing was combined automatically." : "No shared households found."));
    return;
  }
  const rows = all.slice(0, shown).map((p) => {
    const person = (i) => {
      const r = record(i);
      return el("div", { class: r.t === 0 ? "a" : "b" }, el("strong", {}, fullName(r)), el("span", {}, r.v[2] || r.v[3] || r.v[4] || "No contact details"));
    };
    const changed = decisions.has(p.i);
    const label = changed ? "Undo" : auto ? "Keep separate" : "Same person";
    return el("div", { class: "row" + (changed ? " changed" : "") }, person(p.a), person(p.b),
      el("button", { "data-pair": p.i, "aria-label": `${label}: ${fullName(record(p.a))} and ${fullName(record(p.b))}`, onclick: () => {
        if (changed) decisions.delete(p.i); else decisions.set(p.i, !auto);
        drawReview();
        document.querySelector(`[data-pair="${p.i}"]`)?.focus({ preventScroll: true });
      } }, label));
  });
  const more = all.length > shown ? [el("button", { onclick: () => { shown += PAGE; drawReview(); } }, `Show ${num(Math.min(PAGE, all.length - shown))} more`)] : [];
  $("panel").replaceChildren(el("p", {}, intro), ...rows, ...more);
}

/* ---------- Download ---------- */

$("finish").addEventListener("click", (e) => busy(e.target, "Creating", async () => {
  const f = JSON.parse(session.finish(JSON.stringify(Object.fromEntries(decisions))));
  $("doneTitle").textContent = `${count(f.people, "person", "people")} from ${count(f.rows, "row")}`;
  const bits = [f.rows === f.people ? "No rows were combined." : `${count(f.rows - f.people, "duplicate row was", "duplicate rows were")} folded in.`];
  if (f.households) bits.push(`${count(f.households, "household has", "households have")} more than one person. Use “Household number” to send one letter per home.`);
  if (f.refused) bits.push(`${count(f.refused, "automatic match was", "automatic matches were")} left out because it would have joined people who should stay separate.`);
  $("doneLead").textContent = bits.join(" ");
  show("done");
  $("doneTitle").focus();
}));

function download(name, text) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/csv;charset=utf-8" }));
  const a = el("a", { href: url, download: name });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}
$("getClean").addEventListener("click", (e) => busy(e.target, "Preparing", async () => { download("clean-list.csv", session.export_clean()); saved = true; }));
$("getAudit").addEventListener("click", (e) => busy(e.target, "Preparing", async () => download("original-rows.csv", session.export_audit())));
$("back").addEventListener("click", () => { saved = false; show("review"); drawReview(); });

let saved = false;
for (const id of ["restart1", "restart2"]) $(id).addEventListener("click", () => { saved = true; location.reload(); });
addEventListener("beforeunload", (e) => { if (decisions.size && !saved) e.preventDefault(); });

ready.catch((e) => {
  console.error(e);
  fail("The matching engine couldn’t start. Reload the page, or try a current version of Chrome, Edge, Firefox or Safari.");
});
show("start");
