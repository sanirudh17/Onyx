// Interface layer for the refreshed window: icons, gliding selection markers,
// recordings, the Home overview, History detail and Insights. Settings
// behaviour stays in main.ts; this module renders and animates.
import { invoke } from "@tauri-apps/api/core";
import {
  Home03Icon, TimeHalfPassIcon, Analytics01Icon, SparklesIcon, AudioWave01Icon, Mic02Icon, BookOpen01Icon,
  Note01Icon, Settings02Icon, SidebarLeft01Icon, Search01Icon, ArrowRight01Icon, PlayIcon, PauseIcon,
  Copy01Icon, Tick02Icon, PencilEdit02Icon, Delete02Icon, ChartIncreaseIcon, FlashIcon, Clock04Icon,
  Calendar03Icon, AudioWave02Icon, CpuIcon, Mic01Icon, CloudIcon, LaptopIcon,
} from "@hugeicons/core-free-icons";

type IconNode = [string, Record<string, string | number>][];
const ICONS = {
  Home03Icon, TimeHalfPassIcon, Analytics01Icon, SparklesIcon, AudioWave01Icon, Mic02Icon, BookOpen01Icon,
  Note01Icon, Settings02Icon, SidebarLeft01Icon, Search01Icon, ArrowRight01Icon, PlayIcon, PauseIcon,
  Copy01Icon, Tick02Icon, PencilEdit02Icon, Delete02Icon, ChartIncreaseIcon, FlashIcon, Clock04Icon,
  Calendar03Icon, AudioWave02Icon, CpuIcon, Mic01Icon, CloudIcon, LaptopIcon,
} as unknown as Record<string, IconNode>;

const SVG_NS = "http://www.w3.org/2000/svg";
const kebab = (key: string) => key.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

/** An inline Hugeicons SVG (stroke 1.5, currentColor). */
export function icon(name: string, size = 16): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("fill", "none");
  svg.setAttribute("aria-hidden", "true");
  for (const [tag, attrs] of ICONS[name] || []) {
    const el = document.createElementNS(SVG_NS, tag);
    for (const [key, value] of Object.entries(attrs)) if (key !== "key") el.setAttribute(kebab(key), String(value));
    svg.appendChild(el);
  }
  return svg;
}

export function renderIcons(root: ParentNode = document) {
  root.querySelectorAll<HTMLElement>("[data-icon]").forEach((slot) => {
    if (slot.querySelector("svg")) return;
    slot.appendChild(icon(slot.dataset.icon || "", Number(slot.dataset.iconSize) || 16));
  });
}

/** A square icon button with a tooltip and accessible name. */
export function iconButton(name: string, label: string, onClick: () => void, extraClass = ""): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = `icon-btn ${extraClass}`.trim();
  button.title = label;
  button.setAttribute("aria-label", label);
  button.appendChild(icon(name, 15));
  button.addEventListener("click", (e) => { e.stopPropagation(); onClick(); });
  return button;
}

export function copyButton(text: string): HTMLButtonElement {
  const button = iconButton("Copy01Icon", "Copy", () => {
    void navigator.clipboard.writeText(text);
    button.replaceChildren(icon("Tick02Icon", 15));
    button.classList.add("confirmed");
    setTimeout(() => { button.replaceChildren(icon("Copy01Icon", 15)); button.classList.remove("confirmed"); }, 1400);
  });
  return button;
}

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text = "") => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text) node.textContent = text;
  return node;
};

// ── Gliding selection markers ─────────────────────────────────────────────

function placeThumb(group: HTMLElement) {
  const thumb = group.querySelector<HTMLElement>(":scope > .seg-thumb");
  const active = group.querySelector<HTMLElement>(":scope > .toggle-btn.active");
  if (!thumb) return;
  if (!active || active.offsetWidth === 0) { thumb.style.opacity = "0"; return; }
  thumb.style.opacity = "1";
  thumb.style.width = `${active.offsetWidth}px`;
  thumb.style.height = `${active.offsetHeight}px`;
  thumb.style.transform = `translate(${active.offsetLeft}px, ${active.offsetTop}px)`;
}

/** The engine choice as cards: name, where it runs, and a glyph. */
function initEngineCards() {
  const group = document.getElementById("engine-local")?.parentElement;
  if (!group || group.classList.contains("engine-cards")) return;
  group.classList.add("engine-cards");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", "Transcription engine");
  const meta: Record<string, [string, string]> = {
    "engine-local": ["LaptopIcon", "On this PC · CPU · many languages"],
    "engine-parakeet": ["AudioWave01Icon", "On this PC · GPU · live streaming"],
    "engine-cohere": ["CpuIcon", "On this PC · GPU"],
    "engine-cloud": ["CloudIcon", "Groq cloud · needs an API key"],
  };
  group.querySelectorAll<HTMLButtonElement>(".toggle-btn").forEach((button) => {
    const [glyph, where] = meta[button.id] || ["CpuIcon", ""];
    const name = (button.textContent || "").replace(/^Local /, "").trim();
    const mark = el("span", "engine-card-icon"); mark.appendChild(icon(glyph, 16));
    button.replaceChildren(mark, el("span", "engine-card-name", name), el("span", "engine-card-where", where));
    button.setAttribute("role", "radio");
    const sync = () => button.setAttribute("aria-checked", String(button.classList.contains("active")));
    sync();
    new MutationObserver(sync).observe(button, { attributes: true, attributeFilter: ["class"] });
  });
}

function initSegmented() {
  const resize = new ResizeObserver((entries) => entries.forEach((e) => placeThumb(e.target as HTMLElement)));
  document.querySelectorAll<HTMLElement>(".toggle-group").forEach((group) => {
    if (group.classList.contains("engine-cards") || group.querySelector(":scope > .seg-thumb")) return;
    const thumb = el("span", "seg-thumb");
    thumb.setAttribute("aria-hidden", "true");
    group.prepend(thumb);
    group.classList.add("has-thumb", "no-motion");
    placeThumb(group);
    requestAnimationFrame(() => group.classList.remove("no-motion"));
    new MutationObserver(() => placeThumb(group)).observe(group, { subtree: true, attributes: true, attributeFilter: ["class"] });
    resize.observe(group);
  });
}

export function moveNavMarker() {
  const nav = document.getElementById("sidebar-nav");
  const marker = nav?.querySelector<HTMLElement>(".nav-marker");
  const active = nav?.querySelector<HTMLElement>(".nav-item.active");
  if (!marker || !active) return;
  marker.style.transform = `translateY(${active.offsetTop}px)`;
  marker.style.height = `${active.offsetHeight}px`;
}

export function syncSettingsMarker() {
  const bar = document.querySelector<HTMLElement>(".settings-tabs");
  const marker = bar?.querySelector<HTMLElement>(".settings-tab-marker");
  const active = bar?.querySelector<HTMLElement>(".settings-tab.active");
  if (!marker || !active || active.offsetWidth === 0) return;
  marker.style.width = `${active.offsetWidth}px`;
  marker.style.transform = `translateX(${active.offsetLeft}px)`;
}

// ── Recordings ────────────────────────────────────────────────────────────

export const audioIds = new Set<string>();
export async function refreshAudioIds() {
  try {
    const ids = await invoke<string[]>("history_audio_ids");
    audioIds.clear();
    ids.forEach((id) => audioIds.add(id));
  } catch { /* Playback is optional; History still renders. */ }
}

let player: HTMLAudioElement | null = null;
let playerId = "";
let playerUrl = "";
const listeners = new Set<() => void>();
const notify = () => listeners.forEach((fn) => fn());
const clips = new Map<string, { url: string; peaks: number[]; seconds: number }>();

/** Fetch a kept recording once: its object URL and a coarse loudness outline. */
async function loadClip(id: string) {
  const cached = clips.get(id);
  if (cached) return cached;
  const bytes = await invoke<ArrayBuffer>("history_audio", { id });
  const view = new DataView(bytes);
  // 16-bit mono PCM written by Onyx; find the "data" chunk.
  let offset = 12, dataStart = 44, dataLength = bytes.byteLength - 44;
  while (offset + 8 <= bytes.byteLength) {
    const tag = String.fromCharCode(view.getUint8(offset), view.getUint8(offset + 1), view.getUint8(offset + 2), view.getUint8(offset + 3));
    const size = view.getUint32(offset + 4, true);
    if (tag === "data") { dataStart = offset + 8; dataLength = Math.min(size, bytes.byteLength - dataStart); break; }
    offset += 8 + size + (size % 2);
  }
  const samples = Math.floor(dataLength / 2);
  const buckets = 140;
  const per = Math.max(1, Math.floor(samples / buckets));
  const peaks: number[] = [];
  for (let b = 0; b < buckets; b++) {
    let sum = 0, n = 0;
    for (let i = b * per; i < Math.min(samples, (b + 1) * per); i += 2) {
      const v = view.getInt16(dataStart + i * 2, true) / 32768;
      sum += v * v; n++;
    }
    peaks.push(Math.sqrt(n ? sum / n : 0));
  }
  const sorted = [...peaks].sort((x, y) => x - y);
  const top = Math.max(0.01, sorted[Math.floor(sorted.length * 0.95)]);
  const clip = { url: URL.createObjectURL(new Blob([bytes], { type: "audio/wav" })), peaks: peaks.map((p) => Math.min(1, Math.pow(p / top, 0.8))), seconds: samples / 16000 };
  clips.set(id, clip);
  return clip;
}

async function playToggle(id: string) {
  if (player && playerId === id) {
    if (player.paused) await player.play(); else player.pause();
    return;
  }
  player?.pause();
  const clip = await loadClip(id);
  playerUrl = clip.url;
  player = new Audio(playerUrl);
  playerId = id;
  for (const event of ["play", "pause", "ended", "timeupdate"]) player.addEventListener(event, notify);
  await player.play();
}
const isPlaying = (id: string) => playerId === id && !!player && !player.paused;
const progressOf = (id: string) => (playerId === id && player && player.duration ? player.currentTime / player.duration : 0);

/** A small play/pause button for list rows. */
export function playButton(id: string): HTMLButtonElement {
  const button = el("button", "play-btn");
  button.type = "button";
  const paint = () => {
    if (!button.isConnected) { listeners.delete(paint); return; }
    const playing = isPlaying(id);
    button.classList.toggle("playing", playing);
    button.setAttribute("aria-label", playing ? "Pause recording" : "Play recording");
    button.title = playing ? "Pause" : "Play recording";
    button.replaceChildren(icon(playing ? "PauseIcon" : "PlayIcon", 14));
    button.style.setProperty("--progress", String(progressOf(id)));
  };
  listeners.add(paint);
  button.addEventListener("click", (e) => { e.stopPropagation(); playToggle(id).catch(() => { button.disabled = true; button.title = "This recording is no longer available"; }); });
  requestAnimationFrame(paint);
  button.replaceChildren(icon("PlayIcon", 14));
  return button;
}

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

/** The detail pane's player: a waveform of what was said, scrubbable. */
function waveformPlayer(id: string, fallbackSeconds: number): HTMLElement {
  const wrap = el("div", "wave-player");
  const button = playButton(id);
  button.classList.add("wave-play");
  const canvas = el("canvas", "wave-canvas");
  canvas.setAttribute("role", "slider");
  canvas.setAttribute("aria-label", "Recording position");
  canvas.tabIndex = 0;
  const time = el("span", "wave-time", `0:00 / ${clock(fallbackSeconds)}`);
  wrap.append(button, canvas, time);
  let peaks: number[] = new Array(140).fill(0.12);
  let seconds = fallbackSeconds;
  const draw = () => {
    if (!canvas.isConnected) { listeners.delete(draw); return; }
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(w * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr); }
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const styles = getComputedStyle(canvas);
    const played = styles.getPropertyValue("--wave-played").trim() || "#5e6ad2";
    const rest = styles.getPropertyValue("--wave-rest").trim() || "rgba(255,255,255,0.22)";
    const progress = progressOf(id);
    const gap = 1.5, bar = Math.max(1, (w - gap * (peaks.length - 1)) / peaks.length);
    peaks.forEach((p, i) => {
      const x = i * (bar + gap);
      const bh = Math.max(2, p * (h - 4));
      ctx.fillStyle = (i + 0.5) / peaks.length <= progress ? played : rest;
      ctx.beginPath();
      ctx.roundRect(x, (h - bh) / 2, bar, bh, Math.min(bar / 2, 1.5));
      ctx.fill();
    });
    const current = playerId === id && player ? player.currentTime : 0;
    time.textContent = `${clock(current)} / ${clock(seconds)}`;
    canvas.setAttribute("aria-valuenow", String(Math.round(progress * 100)));
  };
  listeners.add(draw);
  const seek = async (fraction: number) => {
    if (playerId !== id || !player) await playToggle(id);
    if (player && player.duration) player.currentTime = Math.max(0, Math.min(1, fraction)) * player.duration;
    notify();
  };
  canvas.addEventListener("click", (e) => { const r = canvas.getBoundingClientRect(); void seek((e.clientX - r.left) / r.width); });
  canvas.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    void seek(progressOf(id) + (e.key === "ArrowRight" ? 0.05 : -0.05));
  });
  loadClip(id).then((clip) => { peaks = clip.peaks; seconds = clip.seconds; draw(); }).catch(() => wrap.classList.add("unavailable"));
  new ResizeObserver(draw).observe(canvas);
  return wrap;
}

// ── Shared helpers over history ───────────────────────────────────────────

interface Item { id: string; timestamp: number; text: string; duration_secs: number; word_count: number }
const TYPING_WPM = 40;
const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
const savedMinutes = (items: Item[]) => Math.max(0, items.reduce((n, i) => n + i.word_count / TYPING_WPM - i.duration_secs / 60, 0));

function streakOf(items: Item[]) {
  const days = new Set(items.map((i) => dayKey(new Date(i.timestamp * 1000))));
  let streak = 0;
  const cursor = new Date(); cursor.setHours(0, 0, 0, 0);
  if (!days.has(dayKey(cursor))) cursor.setDate(cursor.getDate() - 1);
  while (days.has(dayKey(cursor))) { streak++; cursor.setDate(cursor.getDate() - 1); }
  return streak;
}
function minutesLabel(minutes: number) {
  if (minutes < 1) return "0 min";
  if (minutes < 60) return `${Math.round(minutes)} min`;
  const hours = minutes / 60;
  return `${hours < 10 ? hours.toFixed(1) : Math.round(hours)} hr`;
}
function relativeTime(seconds: number): string {
  const diff = Date.now() / 1000 - seconds;
  if (diff < 60) return "Just now";
  if (diff < 3600) return `${Math.floor(diff / 60)} min ago`;
  const date = new Date(seconds * 1000);
  if (date.toDateString() === new Date().toDateString()) return date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

// ── Home ──────────────────────────────────────────────────────────────────

function greeting(): string {
  const hour = new Date().getHours();
  return hour < 5 ? "Working late" : hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";
}

function renderHome(items: Item[]) {
  const today = dayKey(new Date());
  const todays = items.filter((i) => dayKey(new Date(i.timestamp * 1000)) === today);
  const set = (id: string, value: string) => { const node = document.getElementById(id); if (node) node.textContent = value; };
  set("home-today", todays.reduce((n, i) => n + i.word_count, 0).toLocaleString());
  set("home-saved", minutesLabel(savedMinutes(todays)));
  const streak = streakOf(items);
  set("home-streak", String(streak));
  set("home-streak-unit", streak === 1 ? "day" : "days");
  const allWords = items.reduce((n, i) => n + i.word_count, 0);
  set("stat-words", new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 }).format(allWords));
  set("stat-count", items.length.toLocaleString());
  set("home-subtitle", todays.length
    ? `${todays.length} dictation${todays.length === 1 ? "" : "s"} today`
    : "Nothing dictated yet today");

  const list = document.getElementById("home-recent-list");
  if (!list) return;
  list.replaceChildren();
  if (items.length === 0) { list.appendChild(el("p", "empty-note", "Your dictations will appear here.")); return; }
  for (const item of items.slice(0, 30)) {
    const row = el("div", "recent-row");
    const text = el("p", "recent-text", item.text);
    const meta = el("span", "recent-time", relativeTime(item.timestamp));
    const actions = el("div", "recent-actions");
    if (audioIds.has(item.id)) actions.appendChild(playButton(item.id));
    actions.appendChild(copyButton(item.text));
    row.append(text, meta, actions);
    list.appendChild(row);
  }
}

interface SettingsView {
  hotkey: string; engine: string; parakeetModel: string; cohereModel: string; aiEnabled: boolean;
  aiProvider: string; geminiModel: string; aiModel: string; localModel: string;
}
async function renderSetup() {
  let s: SettingsView;
  try { s = await invoke<SettingsView>("get_settings"); } catch { return; }
  const caps = document.getElementById("home-hotkey");
  if (caps) {
    caps.replaceChildren();
    (s.hotkey || "CmdOrCtrl+Shift+Space").replace("CmdOrCtrl", "Ctrl").split("+").forEach((key, i) => {
      if (i) caps.appendChild(el("span", "keycap-plus", "+"));
      caps.appendChild(el("kbd", "keycap", key));
    });
  }
  const engine = s.engine === "parakeet" ? `Parakeet · ${s.parakeetModel === "v3-gguf" ? "TDT v3" : "Unified English"}`
    : s.engine === "cohere" ? "Cohere Transcribe" : s.engine === "cloud" ? "Groq cloud" : "Whisper";
  const cleanup = !s.aiEnabled ? "Off" : s.aiProvider === "local" ? "On-device · S1-mini"
    : s.aiProvider === "gemini" ? `Gemini · ${(s.geminiModel || "").replace(/^gemini-/, "")}` : `Groq · ${(s.aiModel || "").split("/").pop()}`;
  const set = (id: string, value: string) => { const node = document.getElementById(id); if (node) node.textContent = value; };
  set("home-engine", engine);
  set("home-cleanup", cleanup);
}

// ── History detail ────────────────────────────────────────────────────────

interface HistoryBridge { delete: (id: string) => void; update: (id: string, text: string) => void }
const bridge = () => (window as unknown as { __onyxHistory?: HistoryBridge }).__onyxHistory;

function renderDetail(item: Item | null) {
  const pane = document.getElementById("history-detail");
  if (!pane) return;
  pane.replaceChildren();
  if (!item) {
    pane.classList.add("empty");
    pane.appendChild(el("p", "empty-note", "Select a dictation to see it here."));
    return;
  }
  pane.classList.remove("empty");
  const when = new Date(item.timestamp * 1000);
  const head = el("header", "detail-head");
  const titles = el("div");
  titles.append(
    el("h3", "detail-title", when.toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" })),
    el("p", "detail-sub", `${when.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })} · ${relativeTime(item.timestamp)}`),
  );
  const actions = el("div", "detail-actions");
  const body = el("div", "detail-text", item.text);
  const edit = iconButton("PencilEdit02Icon", "Edit text", () => {
    const area = el("textarea", "detail-editor") as HTMLTextAreaElement;
    area.value = item.text;
    const bar = el("div", "detail-edit-bar");
    const cancel = el("button", "btn-secondary", "Cancel") as HTMLButtonElement;
    const save = el("button", "btn-primary", "Save") as HTMLButtonElement;
    cancel.type = save.type = "button";
    cancel.onclick = () => renderDetail(item);
    save.onclick = async () => {
      const text = area.value.trim();
      if (!text) return;
      save.disabled = true;
      try { await invoke("update_transcription", { id: item.id, text }); bridge()?.update(item.id, text); }
      catch { save.disabled = false; save.textContent = "Try again"; }
    };
    bar.append(cancel, save);
    body.replaceWith(area);
    area.after(bar);
    area.focus();
  });
  actions.append(copyButton(item.text), edit, iconButton("Delete02Icon", "Delete", () => bridge()?.delete(item.id), "danger"));
  head.append(titles, actions);
  pane.append(head);
  const metaSlot = el("div");
  pane.append(metaSlot);
  if (audioIds.has(item.id)) pane.appendChild(waveformPlayer(item.id, item.duration_secs));
  pane.appendChild(body);

  metaSlot.replaceWith(facts(item));
}

function facts(item: Item): HTMLElement {
  const line = el("p", "detail-meta");
  const pace = item.duration_secs > 1 ? Math.round(item.word_count / (item.duration_secs / 60)) : 0;
  const kept = new Date((item.timestamp + 7 * 86400) * 1000);
  const parts = [
    `${item.word_count.toLocaleString()} words`,
    clock(item.duration_secs),
    pace ? `${pace} wpm` : "",
    audioIds.has(item.id) ? `recording kept until ${kept.toLocaleDateString(undefined, { month: "short", day: "numeric" })}` : "no recording",
  ].filter(Boolean);
  parts.forEach((part, i) => {
    if (i) line.appendChild(el("span", "meta-dot", "·"));
    line.appendChild(el("span", "", part));
  });
  return line;
}

// ── Insights ──────────────────────────────────────────────────────────────

function renderInsights(items: Item[]) {
  const root = document.getElementById("insights-root");
  if (!root) return;
  root.replaceChildren();
  if (items.length === 0) { root.appendChild(el("p", "empty-note", "Dictate a few times and your patterns will show up here.")); return; }
  const words = items.reduce((n, i) => n + i.word_count, 0);
  const spoken = items.reduce((n, i) => n + i.duration_secs, 0) / 60;
  const pace = spoken > 0 ? Math.round(words / spoken) : 0;

  // Lead: time given back, with the method stated.
  const lead = el("section", "insight-lead");
  const big = el("p", "insight-figure");
  big.append(el("span", "figure-value", minutesLabel(savedMinutes(items))), el("span", "figure-unit", " given back"));
  lead.append(big, el("p", "insight-note",
    `${words.toLocaleString()} words in ${items.length.toLocaleString()} dictations at ${pace} words per minute, against typing at ${TYPING_WPM}.`));

  // Personal bests.
  const perDay = new Map<string, { words: number; count: number }>();
  items.forEach((i) => { const k = dayKey(new Date(i.timestamp * 1000)); const d = perDay.get(k) || { words: 0, count: 0 }; d.words += i.word_count; d.count++; perDay.set(k, d); });
  const hours = new Array(24).fill(0);
  items.forEach((i) => { hours[new Date(i.timestamp * 1000).getHours()]++; });
  const busiest = hours.indexOf(Math.max(...hours));
  const hourLabel = (h: number) => new Date(2000, 0, 1, h).toLocaleTimeString([], { hour: "numeric" });
  const bests = el("section", "insight-bests");
  bests.appendChild(el("h3", "subsection-title", "Personal bests"));
  const tiles = el("div", "best-tiles");
  for (const [glyph, value, label] of [
    ["AudioWave02Icon", Math.max(...items.map((i) => i.word_count)).toLocaleString(), "words in one dictation"],
    ["ChartIncreaseIcon", Math.max(...[...perDay.values()].map((d) => d.words)).toLocaleString(), "words in a day"],
    ["FlashIcon", String(Math.max(...[...perDay.values()].map((d) => d.count))), "dictations in a day"],
    ["Clock04Icon", `${hourLabel(busiest)}–${hourLabel((busiest + 1) % 24)}`, "when you dictate most"],
  ]) {
    const tile = el("div", "best-tile");
    const mark = el("span", "best-icon"); mark.appendChild(icon(glyph, 16));
    tile.append(mark, el("span", "best-value", value), el("span", "best-label", label));
    tiles.appendChild(tile);
  }
  bests.appendChild(tiles);

  // Activity: 18 weeks of days, deeper indigo for more words.
  const activity = el("section", "insight-activity");
  const head = el("div", "activity-head");
  const longest = (() => {
    let best = 0, run = 0; const d = new Date(); d.setHours(0, 0, 0, 0);
    for (let n = 0; n < 400; n++) { if (perDay.has(dayKey(d))) { run++; best = Math.max(best, run); } else run = 0; d.setDate(d.getDate() - 1); }
    return best;
  })();
  head.append(el("h3", "subsection-title", `${streakOf(items)} day streak`), el("span", "activity-meta", `Longest ${longest} days`));
  const grid = el("div", "activity-grid");
  grid.setAttribute("role", "img");
  const peak = Math.max(1, ...[...perDay.values()].map((d) => d.words));
  /** Fill the grid with square days sized to the card: as many weeks as fit. */
  const fillGrid = (cell: number, weeks: number) => {
    const gap = Math.max(3, Math.round(cell * 0.2));
    grid.style.gridTemplateRows = `repeat(7, ${cell}px)`;
    grid.style.gridAutoColumns = `${cell}px`;
    grid.style.gap = `${gap}px`;
    grid.setAttribute("aria-label", `Daily activity over the last ${weeks} weeks`);
    grid.replaceChildren();
    const start = new Date(); start.setHours(0, 0, 0, 0);
    start.setDate(start.getDate() - start.getDay() - (weeks - 1) * 7);
    for (let w = 0; w < weeks; w++) {
      for (let d = 0; d < 7; d++) {
        const day = new Date(start); day.setDate(start.getDate() + w * 7 + d);
        const square = el("span", "activity-cell");
        const stats = perDay.get(dayKey(day));
        if (day > new Date()) square.classList.add("future");
        else if (stats) {
          square.style.setProperty("--level", String(0.25 + 0.75 * Math.sqrt(stats.words / peak)));
          square.classList.add("active");
        }
        square.title = `${day.toLocaleDateString(undefined, { month: "short", day: "numeric" })}: ${stats ? `${stats.words.toLocaleString()} words` : "no dictation"}`;
        grid.appendChild(square);
      }
    }
  };
  fillGrid(14, 20);
  // Once laid out, size the squares to the card's real width and height.
  requestAnimationFrame(() => {
    const boxW = grid.parentElement?.clientWidth || 0, boxH = grid.parentElement?.clientHeight || 0;
    if (!boxW || !boxH) return;
    const innerW = boxW - 32, innerH = boxH - 64;
    const cell = Math.max(10, Math.min(22, Math.floor((innerH - 6 * 4) / 7)));
    const gap = Math.max(3, Math.round(cell * 0.2));
    const weeks = Math.max(8, Math.min(53, Math.floor((innerW + gap) / (cell + gap))));
    fillGrid(cell, weeks);
  });
  activity.append(head, grid);

  // When in the day: share of dictations per hour.
  const rhythm = el("section", "insight-hours");
  rhythm.append(el("h3", "subsection-title", "When you dictate"));
  const bars = el("div", "hour-bars");
  bars.setAttribute("role", "img");
  bars.setAttribute("aria-label", `Most dictation happens around ${hourLabel(busiest)}`);
  const top = Math.max(1, ...hours);
  hours.forEach((count, h) => {
    const bar = el("span", "hour-bar" + (h === busiest ? " peak" : ""));
    bar.style.setProperty("--h", String(count / top));
    bar.title = `${hourLabel(h)}: ${count} dictation${count === 1 ? "" : "s"}`;
    bars.appendChild(bar);
  });
  const axis = el("div", "hour-axis");
  ["12 am", "6 am", "12 pm", "6 pm", ""].forEach((label) => axis.appendChild(el("span", "", label)));
  rhythm.append(bars, axis);

  const row = el("div", "insight-row");
  row.append(activity, rhythm);
  root.append(lead, bests, row);
}

let lastInsightItems: Item[] = [];
let insightWidth = 0;

// ── Startup ───────────────────────────────────────────────────────────────

function init() {
  renderIcons();
  initEngineCards();
  initSegmented();
  const title = document.getElementById("home-title");
  if (title) title.textContent = greeting();
  void renderSetup();
  document.querySelectorAll<HTMLElement>("[data-goto]").forEach((button) =>
    button.addEventListener("click", () => window.dispatchEvent(new CustomEvent("onyx:show-page", { detail: button.dataset.goto }))));
  requestAnimationFrame(() => { moveNavMarker(); syncSettingsMarker(); document.documentElement.classList.add("markers-ready"); });
  new ResizeObserver(() => { moveNavMarker(); syncSettingsMarker(); }).observe(document.body);
  window.addEventListener("onyx:page", (e) => {
    if ((e as CustomEvent<string>).detail === "home") {
      void renderSetup();
      const t = document.getElementById("home-title"); if (t) t.textContent = greeting();
    }
  });
  window.addEventListener("onyx:history", (e) => {
    const items = ((e as CustomEvent<{ items: Item[] }>).detail?.items) || [];
    renderHome(items);
    lastInsightItems = items;
    renderInsights(items);
    renderIcons();
  });
  const insights = document.getElementById("insights-root");
  if (insights) new ResizeObserver(() => {
    const w = Math.round(insights.clientWidth / 40);
    if (w && w !== insightWidth && lastInsightItems.length) { insightWidth = w; renderInsights(lastInsightItems); renderIcons(insights); }
  }).observe(insights);
  window.addEventListener("onyx:history-select", (e) => renderDetail((e as CustomEvent<Item | null>).detail));
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
else init();
