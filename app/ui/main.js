const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const SERVER = "http://TODO-your-pagu-server-ip:8770/news";
const FORGEJO = "https://TODO-your-forgejo-domain";
const REFRESH_MS = 30000;
const BUBBLE_MS = 12000;
const LEAVE_MS = 1000; // time to move from the crab to its bubble without losing it
const DAY_MS = 24 * 60 * 60 * 1000;
// What each snooze button does: for how long, and what pagu answers.
const SNOOZES = {
  "snooze-day": [DAY_MS, "a day"],
  "snooze-week": [7 * DAY_MS, "a week"],
  "snooze-month": [30 * DAY_MS, "a month"],
};
const TELL_MIN_MS = 5 * 60 * 1000; // pagu tells some news by itself every 5 to 15 minutes
const TELL_MAX_MS = 15 * 60 * 1000;
const LOOK_AROUND_MS = 1500; // between two birds
const NAP_AFTER_MS = 30 * 60 * 1000; // without the user touching pagu
const STARTLE_EVERY_MS = 5 * 60 * 1000;

// What an idle crab does by itself: something small every 10 to 30 seconds, something bigger every 2 to 5 minutes.
const SMALL_ACTS = ["look", "snap", "tap", "wipe"];
const BIG_ACTS = ["stretch", "shuffle", "repair", "bubbles", "snack", "stroll", "dance"];

// Made-up news, for trying the behaviours from the Debug menu.
const link = (item) => `https://example.com/?pagu-sample=${item}`;
const NEWS = [
  { text: "Claude finished a thread and has a question", url: link("claude-question"), sample: true },
  { text: "CI failed on infra, at the deploy step", url: link("infra-ci"), sample: true },
];
const WORRY = { text: "Last night's backup never ran", url: link("backup"), sample: true };
const BIRD = { url: link("bird"), sample: true, card: { kind: "bird", name: "Petirrojo" } };
const QUIET = { text: "Nothing new" };
const OFFLINE = { text: "I can't reach the homelab" };

const host = document.getElementById("crab");
const bubble = document.getElementById("bubble");
const crab = createCrab(host);
host.className = "crab";

let item = QUIET;
let nextNews = 0;
let live = []; // what the server says, without what is snoozed
let updates = []; // a major release waiting for a yes
let shownKey = ""; // the mood and item last shown because of the server
let turn = 0; // goes up whenever the crab starts something else
let showingCard = false;
let inCorner = false;
let visible = false; // false while something is fullscreen on this screen
let failures = 0;
let nextQuiet = 0;
let nextPhrase = Math.floor(Math.random() * 4);
let muted = false;
let announcing = false;
let announceTimer = 0;
let hovered = false; // stays true for a moment after the cursor leaves
let leaveTimer = 0;
let clickable = false;
let grab = null;
let pressed = ""; // id of what the button went down on
let dragging = false;
let lastTouch = Date.now(); // when the user last hovered pagu, or it last woke up
let lastStartle = 0;
let lastAct = "";
let nextBigAct = 0;
let cursor = null;
let beforeLight = null; // what the bubble said before the cursor went onto a light

// Threads and PRs don't interrupt. Each one turns a light of the rack yellow.
const isLight = ({ id }) => /^(agent-|pull:|upgrade:|github-pr:)/.test(id ?? "");
const lightNews = () => live.filter(isLight);
const spokenNews = () => live.filter((news) => !isLight(news));

function updateBubble() {
  bubble.classList.toggle("shown", !dragging && (hovered || announcing));
}

function announce(on) {
  clearTimeout(announceTimer);
  announcing = on && !muted;
  if (announcing) crab.stopAct();
  if (announcing) announceTimer = setTimeout(() => announce(false), BUBBLE_MS);
  updateBubble();
}

function setItem(newItem) {
  beforeLight = null;
  item = newItem;
  document.getElementById("text").textContent = item.text;
  showActions();
  document.getElementById("tag").hidden = !item.sample;
}

// The icons under the news. Choosing how long to snooze takes their place.
function showActions(choosing = false) {
  const ownsUrl = item.url?.startsWith("t3code://"); // the news is only its own prompt
  const draft = ownsUrl || item.draft;
  const canFix = item.id && item.level === "alert";
  const show = {
    hint: item.version,
    open: item.url && !ownsUrl && !item.version,
    fix: draft || canFix,
    snooze: item.id && item.level !== "flash",
  };
  for (const [id, shown] of Object.entries(show)) document.getElementById(id).hidden = choosing || !shown;
  for (const id in SNOOZES) document.getElementById(id).hidden = !choosing;
  document.getElementById("fix").title = draft ? "Open in T3 Code" : "Fix in T3 Code";
}

// Back from bird watching. False if the crab was given something else to do on the way.
async function goHome(thisTurn) {
  if (!inCorner) return true;
  setItem(QUIET);
  crab.walkAway();
  await invoke("walk", { toCorner: false });
  if (turn !== thisTurn) return false;
  inCorner = false;
  return true;
}

async function setMood(mood, newItem) {
  const thisTurn = ++turn;
  showingCard = false;
  announce(false);
  if (!(await goHome(thisTurn))) return;
  setItem(newItem);
  await crab.setMood(mood);
  if (mood === "news" || mood === "worried") announce(true);
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const isBird = ({ card }) => card?.kind === "bird";

function birdPhrase({ name, new: isNew }) {
  const a = /^[aeiouáéíóú]/i.test(name) ? "an" : "a";
  const A = a === "an" ? "An" : "A";
  if (isNew) return `Wow, ${a} ${name}! I've never seen one before`;
  const phrases = [
    `Look! ${A} ${name}!`,
    `Shh… there's ${a} ${name} over there`,
    `I spy with my little eye… ${a} ${name}!`,
    `Quick, come and see! ${A} ${name}!`,
  ];
  return phrases[nextPhrase++ % phrases.length];
}

// Flash cards are shown once and never again. Birds go first, so one trip to the corner covers them all.
function nextCard() {
  const cards = spokenNews().filter(({ id, level }) => level === "flash" && !seen.has(id));
  return cards.find(isBird) ?? cards[0];
}

async function showCard(news) {
  const thisTurn = ++turn;
  showingCard = true;
  announce(false);
  await (isBird(news) ? watchBirds(news, thisTurn) : showPlainCard(news, thisTurn));
  while (hovered && turn === thisTurn) await sleep(200);
  if (turn !== thisTurn) return;
  showingCard = false;
  shownKey = "";
  showLive();
}

async function showPlainCard(news, thisTurn) {
  if (!(await goHome(thisTurn))) return;
  remember(news);
  setItem(news);
  await crab.setMood("news");
  if (turn !== thisTurn) return;
  announce(true);
  await sleep(BUBBLE_MS);
}

// The crab goes to the corner and spots the birds one by one.
async function watchBirds(firstBird, thisTurn) {
  inCorner = true;
  setItem(QUIET);
  crab.walkAway();
  await invoke("walk", { toCorner: true });
  if (turn !== thisTurn) return;
  // The crab looks off the screen, so its bubble goes on the other side.
  bubble.classList.toggle("faces-left", !host.classList.contains("faces-left"));
  crab.setMood("bird");

  let bird = firstBird;
  while (bird && isBird(bird)) {
    remember(bird);
    setItem({ ...bird, text: birdPhrase(bird.card) });
    announce(true);
    await sleep(BUBBLE_MS);
    if (turn !== thisTurn) return;
    announce(false);
    await sleep(LOOK_AROUND_MS);
    if (turn !== thisTurn) return;
    bird = nextCard();
  }
}

function showSample(mood) {
  if (mood === "bird") showCard(BIRD);
  if (mood === "news") setMood(mood, NEWS[nextNews++ % NEWS.length]);
  if (mood === "worried") setMood(mood, WORRY);
  if (mood === "hiding") setMood(mood, OFFLINE);
  if (mood === "idle") {
    showingCard = false;
    shownKey = "";
    showLive();
  }
}

const seen = new Set(JSON.parse(localStorage.getItem("seen") ?? "[]"));
function remember({ id }) {
  if (id) seen.add(id);
  localStorage.setItem("seen", JSON.stringify([...seen]));
}

const snoozed = JSON.parse(localStorage.getItem("snoozed") ?? "{}"); // id: when it may come back
const dismissed = new Set(JSON.parse(localStorage.getItem("dismissed") ?? "[]"));
const isAwake = ({ id }) => !(snoozed[id] > Date.now()) && !dismissed.has(id);

function snooze({ id }, [ms, words]) {
  snoozed[id] = Date.now() + ms;
  for (const old in snoozed) if (isAwake({ id: old })) delete snoozed[old];
  localStorage.setItem("snoozed", JSON.stringify(snoozed));
  live = live.filter(isAwake);
  crab.setLights(lightNews().length);
  announce(false);
  setItem({ text: `OK, not a word about that for ${words}` });
  // The crab moves on when the cursor leaves.
  if (host.dataset.mood !== "idle") shownKey = "";
}

// Right click: this news is over for good.
function dismiss(news) {
  if (news.id) {
    dismissed.add(news.id);
    localStorage.setItem("dismissed", JSON.stringify([...dismissed]));
    live = live.filter(isAwake);
    updates = updates.filter(isAwake);
    crab.setLights(lightNews().length);
  }
  clearTimeout(leaveTimer);
  hovered = false;
  announce(false);
  // A crab that was busy with this news goes back to what it was doing.
  const busyWithIt = news === item && (host.dataset.mood !== "idle" || showingCard);
  setItem(QUIET);
  if (busyWithIt) showSample("idle");
}

// Opens T3 Code with the prompt written but not sent. T3 Code can also pick the project from a
// `repo` in the link, but not for a Forgejo of our own, so the prompt names the repo.
// Most of the homelab lives in infra.
function fixLink({ id, text, url, source, since }) {
  const repo = url.startsWith(`${FORGEJO}/TODO-your-user/`) ? url.split("/")[4] : "infra";
  const details = [`source: ${source}`, `id: ${id}`, `since: ${since}`, url && `link: ${url}`].filter(Boolean);
  const prompt = `pagu says something is broken:\n\n> ${text}\n\n${details.join("\n")}\n\nFind out why and fix it. Start from the ${repo} repo on TODO-your-server (${FORGEJO}/TODO-your-user/${repo}).`;
  return `t3code://new?prompt=${encodeURIComponent(prompt)}`;
}

const interrupts = ({ level }) => level === "alert" || level === "ask";

// Only broken things and things that wait for the user move the crab.
// The rest waits for a hover or for `tellNews`.
function showLive() {
  if (showingCard) return;
  const card = nextCard();
  if (card && visible && failures <= 1) {
    showCard(card);
    return;
  }
  const top = [...spokenNews(), ...updates].find((news) => interrupts(news) && isAwake(news) && !seen.has(news.id));
  const mood = failures > 1 ? "hiding" : !top ? "idle" : top.level === "alert" ? "worried" : "news";
  const key = mood + (mood === "hiding" ? "" : (top?.id ?? ""));
  if (key === shownKey) return;
  shownKey = key;
  setMood(mood, mood === "hiding" ? OFFLINE : (top ?? QUIET));
}

async function refresh() {
  try {
    const response = await fetch(SERVER, { signal: AbortSignal.timeout(8000) });
    if (!response.ok) throw new Error(response.status);
    const { news, sources } = await response.json();
    live = news.filter(isAwake);
    failures = 0;
    // Forget what is over, so it counts as new if it happens again. A server that has just
    // started has not looked everywhere yet, so its list says nothing about what is over.
    if (Object.values(sources).every(({ ok }) => ok !== null)) {
      for (const set of [seen, dismissed]) {
        for (const id of set) if (!news.some((entry) => entry.id === id) && !id.startsWith("update:")) set.delete(id);
      }
    }
    localStorage.setItem("dismissed", JSON.stringify([...dismissed]));
    crab.setLights(lightNews().length);
    localStorage.setItem("seen", JSON.stringify([...seen]));
  } catch {
    failures += 1;
  }
  // Never swap what the user is reading.
  if (!hovered) showLive();
}

async function installUpdate({ version }) {
  setItem({ text: `Updating to ${version}…` });
  try {
    await invoke("install_update", { version });
  } catch (error) {
    console.error(error);
    setItem({ text: `I couldn't update to ${version}. Click to try again`, version });
  }
}

// Each hover on a quiet crab tells the next thing.
function tellQuietNews() {
  if (host.dataset.mood !== "idle" || showingCard || inCorner || announcing) return;
  const quiet = spokenNews().filter(({ level }) => level !== "flash");
  setItem(quiet.length ? quiet[nextQuiet++ % quiet.length] : QUIET);
}

// Says the next news without waiting for a hover. The crab keeps its mood, so it still
// looks worried if something is broken, and goes back to that news afterwards.
async function tellNews() {
  const busy = hovered || grab || announcing || showingCard || inCorner || host.dataset.mood === "hiding";
  if (busy || muted || !visible) return;
  const news = spokenNews().filter((news) => news.level !== "flash" && !(interrupts(news) && seen.has(news.id)));
  if (!news.length) return;

  const thisTurn = turn;
  const before = item;
  setItem(news[nextQuiet++ % news.length]);
  announce(true);
  await sleep(BUBBLE_MS + LEAVE_MS);
  while (hovered) await sleep(200);
  if (turn === thisTurn && host.dataset.mood !== "idle") setItem(before);
}

async function keepTelling() {
  while (true) {
    await sleep(TELL_MIN_MS + Math.random() * (TELL_MAX_MS - TELL_MIN_MS));
    await tellNews();
  }
}

function chooseAct() {
  const now = Date.now();
  if (now - lastTouch > NAP_AFTER_MS) {
    lastTouch = now;
    return "nap";
  }
  let choices = SMALL_ACTS;
  if (now > nextBigAct) {
    nextBigAct = now + (2 + Math.random() * 3) * 60 * 1000;
    choices = [...BIG_ACTS];
    if (new Date().getHours() < 5) choices.push("coffee");
    if (isChristmas(new Date())) choices.push("snowflake");
  }
  choices = choices.filter((act) => act !== lastAct);
  return choices[Math.floor(Math.random() * choices.length)];
}

async function keepPlaying() {
  while (true) {
    await sleep(10000 + Math.random() * 20000);
    const busy = hovered || grab || announcing || showingCard || inCorner || host.dataset.act;
    if (busy || !visible || host.dataset.mood !== "idle") continue;
    lastAct = chooseAct();
    crab.play(lastAct);
  }
}

// The eyes follow the cursor while it is over the window, and pagu ducks if it comes at it fast.
function watchCursor(x, y) {
  const inside = x >= 0 && y >= 0 && x < innerWidth && y < innerHeight;
  if (inside) crab.lookAt(x, y);
  else crab.lookAt();

  const box = host.getBoundingClientRect();
  const distance = ([x, y]) => Math.hypot(x - (box.left + 100), y - (box.top + 85));
  const rushed = cursor && inside && distance([x, y]) < 110 && distance(cursor) - distance([x, y]) > 70;
  cursor = inside ? [x, y] : null;
  if (rushed && !announcing && !showingCard && Date.now() - lastStartle > STARTLE_EVERY_MS) {
    lastStartle = Date.now();
    crab.play("startle");
  }
}

function setFacesLeft(facesLeft) {
  host.classList.toggle("faces-left", facesLeft);
  bubble.classList.toggle("faces-left", facesLeft);
}

function isOnCrab(x, y) {
  const target = document.elementFromPoint(x, y);
  if (!target || target === document.body || target === document.documentElement) return false;
  if (target.tagName === "CANVAS") return isPainted(target, x, y);
  return target !== host && !target.classList.contains("figure");
}

const probe = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
function isPainted(canvas, x, y) {
  const box = canvas.getBoundingClientRect();
  const mirrored = new DOMMatrix(getComputedStyle(canvas.parentElement).transform).a < 0;
  const u = (mirrored ? box.right - x : x - box.left) / box.width;
  const v = (y - box.top) / box.height;
  probe.clearRect(0, 0, 1, 1);
  probe.drawImage(canvas, -Math.floor(u * canvas.width), -Math.floor(v * canvas.height));
  return probe.getImageData(0, 0, 1, 1).data[3] > 128;
}

listen("cursor", ({ payload: [x, y] }) => {
  if (grab) return;
  const isOver = visible && isOnCrab(x, y);
  const light = isOver ? lightNews()[crab.lightAt(x, y)] : undefined;
  if (isOver) {
    clearTimeout(leaveTimer);
    if (!hovered) {
      tellQuietNews();
      if (host.dataset.act !== "startle") crab.stopAct();
    }
    hovered = true;
    if (light && light.id !== item.id) {
      const before = beforeLight ?? item;
      setItem(light);
      beforeLight = before;
    }
    lastTouch = Date.now();
    updateBubble();
  } else if (clickable) {
    leaveTimer = setTimeout(leave, LEAVE_MS);
  }
  if (isOver !== clickable) {
    clickable = isOver;
    invoke("set_clickable", { clickable });
  }
  watchCursor(x, y);
});

function leave() {
  hovered = false;
  if (beforeLight) setItem(beforeLight);
  else showActions(); // closes the snooze choices
  updateBubble();
  showLive();
}
listen("faces-left", ({ payload }) => setFacesLeft(payload));
listen("mood", ({ payload }) => showSample(payload));
listen("act", async ({ payload }) => {
  shownKey = "idle"; // real news that needs the user comes back with the next refresh
  await setMood("idle", QUIET);
  crab.play(payload);
});
listen("style", ({ payload }) => crab.setStyle(payload));
listen("visible", ({ payload }) => (visible = payload));
listen("update", ({ payload: version }) => {
  updates = [{ id: `update:${version}`, level: "ask", text: `pagu ${version} is ready. Shall I update?`, version }].filter(isAwake);
  if (!hovered) showLive();
});
listen("muted", ({ payload }) => {
  muted = payload;
  announce(false);
});

document.addEventListener("pointerdown", (event) => {
  if (event.button !== 0) return;
  document.body.setPointerCapture(event.pointerId);
  grab = [event.clientX, event.clientY];
  pressed = event.target.id;
});
document.addEventListener("pointermove", (event) => {
  if (!grab) return;
  dragging ||= Math.hypot(event.clientX - grab[0], event.clientY - grab[1]) > 4;
  if (dragging) {
    updateBubble();
    invoke("drag", { grab });
  }
});
document.addEventListener("pointerup", () => {
  if (!grab) return;
  if (dragging) {
    invoke("drop_here");
    crab.play("dizzy");
  } else if (pressed === "snooze") {
    showActions(true);
  } else if (pressed in SNOOZES) {
    snooze(item, SNOOZES[pressed]);
  } else if (!document.getElementById("snooze-day").hidden) {
    showActions(); // a click anywhere else only closes the choices
  } else if (item.version) {
    installUpdate(item);
  } else {
    // A click anywhere else on pagu opens the news too.
    const ownDraft = item.draft ?? (item.url?.startsWith("t3code://") ? item.url : null);
    const url = pressed === "fix" ? (ownDraft ?? fixLink(item)) : item.url;
    if (url) invoke("open_link", { url });
    // A light stays on until its thread or PR is over, or dismissed.
    if (!isLight(item)) {
      if (host.dataset.mood !== "idle") remember(item);
      if (item.id || item.sample) showSample("idle");
    }
  }
  grab = null;
  dragging = false;
});
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  const light = lightNews()[crab.lightAt(event.clientX, event.clientY)];
  if (light) dismiss(light);
  else if (event.target.closest("#bubble")) dismiss(item);
  else invoke("open_menu");
});

invoke("start", { styles: styles.map(({ id, name }) => ({ id, name })) }).then((settings) => {
  muted = settings.muted;
  crab.setStyle(settings.style);
  setMood("idle", QUIET);
  refresh();
  setInterval(refresh, REFRESH_MS);
  keepTelling();
  keepPlaying();
});
