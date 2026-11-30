// Interface layer for the refreshed window: icons, sliding selection markers,
// History playback, the Home overview and Insights. Behaviour of settings stays
// in main.ts; this module only renders and animates.
import { invoke } from "@tauri-apps/api/core";
// Small interface glyphs, drawn in the sidebar's own style: 16px grid,
// 1.2-1.4 px strokes, round caps.
const GLYPHS: Record<string, string> = {
  PlayIcon: '<path d="M5.5 3.8v8.4a.6.6 0 00.9.5l6.6-4.2a.6.6 0 000-1L6.4 3.3a.6.6 0 00-.9.5z" fill="currentColor"/>',
  PauseIcon: '<rect x="4.5" y="3.5" width="2.4" height="9" rx=".8" fill="currentColor"/><rect x="9.1" y="3.5" width="2.4" height="9" rx=".8" fill="currentColor"/>',
  Copy01Icon: '<rect x="5.5" y="5.5" width="8" height="8" rx="1.6" stroke="currentColor" stroke-width="1.2"/><path d="M10.5 5.5V4a1.5 1.5 0 00-1.5-1.5H4A1.5 1.5 0 002.5 4v5A1.5 1.5 0 004 10.5h1.5" stroke="currentColor" stroke-width="1.2"/>',
  Tick02Icon: '<path d="M3.5 8.5l3 3 6-7" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>',
};

const SVG_NS = "http://www.w3.org/2000/svg";

/** An inline interface glyph (currentColor). */
export function icon(name: string, size = 16): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("fill", "none");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = GLYPHS[name] || "";
  return svg;
}

function renderIcons(root: ParentNode = document) {
  root.querySelectorAll<HTMLElement>("[data-icon]").forEach((slot) => {
    if (slot.querySelector("svg")) return;
    slot.appendChild(icon(slot.dataset.icon || "", Number(slot.dataset.iconSize) || 16));
  });
}

// ── Sliding selection markers ─────────────────────────────────────────────
// One thumb per option group glides to the active option; the sidebar and the
// Settings section bar each have a marker that follows the active entry.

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

function initSegmented() {
  const resize = new ResizeObserver((entries) => entries.forEach((e) => placeThumb(e.target as HTMLElement)));
  document.querySelectorAll<HTMLElement>(".toggle-group").forEach((group) => {
    if (group.querySelector(":scope > .seg-thumb")) return;
    const thumb = document.createElement("span");
    thumb.className = "seg-thumb";
    thumb.setAttribute("aria-hidden", "true");
    group.prepend(thumb);
    group.classList.add("has-thumb");
    // First placement without motion, so the thumb never flies in on load.
    group.classList.add("no-motion");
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

// ── History playback ──────────────────────────────────────────────────────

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
const playerButtons = new Set<HTMLButtonElement>();

function paintPlayButton(button: HTMLButtonElement) {
  const playing = button.dataset.id === playerId && !!player && !player.paused;
  button.classList.toggle("playing", playing);
  button.setAttribute("aria-label", playing ? "Pause recording" : "Play recording");
  button.replaceChildren(icon(playing ? "PauseIcon" : "PlayIcon", 14));
}
function syncPlayButtons() {
  playerButtons.forEach((button) => {
    // Rows are re-rendered often; forget buttons that left the page.
    if (!button.isConnected) { playerButtons.delete(button); return; }
    paintPlayButton(button);
  });
}

async function toggle(id: string) {
  if (player && playerId === id) {
    if (player.paused) await player.play(); else player.pause();
    syncPlayButtons();
    return;
  }
  player?.pause();
  if (playerUrl) URL.revokeObjectURL(playerUrl);
  const bytes = await invoke<ArrayBuffer>("history_audio", { id });
  playerUrl = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
  player = new Audio(playerUrl);
  playerId = id;
  player.addEventListener("ended", syncPlayButtons);
  player.addEventListener("pause", syncPlayButtons);
  player.addEventListener("play", syncPlayButtons);
  player.addEventListener("timeupdate", () => {
    const progress = player && player.duration ? player.currentTime / player.duration : 0;
    playerButtons.forEach((b) => { if (b.dataset.id === playerId) b.style.setProperty("--progress", String(progress)); });
  });
  await player.play();
}

export function playButton(id: string): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "play-btn";
  button.dataset.id = id;
  button.title = "Play recording";
  playerButtons.add(button);
  button.addEventListener("click", (e) => {
    e.stopPropagation();
    toggle(id).catch(() => { button.title = "This recording is no longer available"; button.disabled = true; });
  });
  paintPlayButton(button);
  return button;
}

// ── Home overview ─────────────────────────────────────────────────────────

interface Item { id: string; timestamp: number; text: string; duration_secs: number; word_count: number }

function greeting(): string {
  const hour = new Date().getHours();
  return hour < 5 ? "Working late" : hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";
}

function relativeTime(seconds: number): string {
  const diff = Date.now() / 1000 - seconds;
  if (diff < 60) return "Just now";
  if (diff < 3600) return `${Math.floor(diff / 60)} min ago`;
  const date = new Date(seconds * 1000);
  const today = new Date();
  if (date.toDateString() === today.toDateString()) return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function renderRecent(items: Item[]) {
  const list = document.getElementById("home-recent-list");
  if (!list) return;
  list.replaceChildren();
  if (items.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-note";
    empty.textContent = "Your dictations will appear here.";
    list.appendChild(empty);
    return;
  }
  for (const item of items.slice(0, 5)) {
    const row = document.createElement("div");
    row.className = "recent-row";
    const text = document.createElement("p");
    text.className = "recent-text";
    text.textContent = item.text;
    const meta = document.createElement("span");
    meta.className = "recent-time";
    meta.textContent = relativeTime(item.timestamp);
    const actions = document.createElement("div");
    actions.className = "recent-actions";
    if (audioIds.has(item.id)) actions.appendChild(playButton(item.id));
    const copy = document.createElement("button");
    copy.type = "button";
    copy.className = "icon-btn";
    copy.title = "Copy";
    copy.setAttribute("aria-label", "Copy text");
    copy.appendChild(icon("Copy01Icon", 14));
    copy.addEventListener("click", () => {
      void navigator.clipboard.writeText(item.text);
      copy.replaceChildren(icon("Tick02Icon", 14));
      setTimeout(() => copy.replaceChildren(icon("Copy01Icon", 14)), 1500);
    });
    actions.appendChild(copy);
    row.append(text, meta, actions);
    list.appendChild(row);
  }
}

async function renderHotkey() {
  try {
    const settings = await invoke<{ hotkey: string }>("get_settings");
    const kbd = document.getElementById("home-hotkey");
    if (kbd && settings.hotkey) kbd.textContent = settings.hotkey.replace("CmdOrCtrl", "Ctrl").split("+").join(" + ");
  } catch { /* keep the default label */ }
}

// ── Insights ──────────────────────────────────────────────────────────────

const TYPING_WPM = 40;

function formatDuration(minutes: number): string {
  if (minutes < 1) return "under a minute";
  if (minutes < 60) return `${Math.round(minutes)} minute${Math.round(minutes) === 1 ? "" : "s"}`;
  const hours = minutes / 60;
  return `${hours < 10 ? hours.toFixed(1) : Math.round(hours)} hours`;
}

function dayKey(d: Date) { return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`; }

function renderInsights(items: Item[]) {
  const root = document.getElementById("insights-root");
  if (!root) return;
  root.replaceChildren();
  if (items.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-note";
    empty.textContent = "Dictate a few times and your patterns will show up here.";
    root.appendChild(empty);
    return;
  }
  const words = items.reduce((n, i) => n + i.word_count, 0);
  const spokenMinutes = items.reduce((n, i) => n + i.duration_secs, 0) / 60;
  const savedMinutes = Math.max(0, words / TYPING_WPM - spokenMinutes);
  const pace = spokenMinutes > 0 ? Math.round(words / spokenMinutes) : 0;

  const summary = document.createElement("p");
  summary.className = "insight-summary";
  summary.textContent = `You have dictated ${words.toLocaleString()} words in ${items.length.toLocaleString()} dictations, about ${formatDuration(savedMinutes)} saved compared with typing.`;
  const note = document.createElement("p");
  note.className = "insight-note";
  note.textContent = `Estimate based on a ${TYPING_WPM} words-per-minute typing pace.`;

  // Last 14 days, words per day.
  const perDay = new Map<string, number>();
  items.forEach((i) => { const k = dayKey(new Date(i.timestamp * 1000)); perDay.set(k, (perDay.get(k) || 0) + i.word_count); });
  const days: { label: string; words: number; today: boolean }[] = [];
  for (let offset = 13; offset >= 0; offset--) {
    const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - offset);
    days.push({ label: d.toLocaleDateString(undefined, { weekday: "narrow" }), words: perDay.get(dayKey(d)) || 0, today: offset === 0 });
  }
  const peak = Math.max(1, ...days.map((d) => d.words));
  const chart = document.createElement("figure");
  chart.className = "insight-chart";
  const chartTitle = document.createElement("figcaption");
  chartTitle.className = "subsection-title";
  chartTitle.textContent = "Words per day, last 14 days";
  const bars = document.createElement("div");
  bars.className = "chart-bars";
  bars.setAttribute("role", "img");
  bars.setAttribute("aria-label", days.map((d) => `${d.words} words`).join(", "));
  days.forEach((d) => {
    const col = document.createElement("div");
    col.className = "chart-col" + (d.today ? " today" : "");
    col.title = `${d.words.toLocaleString()} words`;
    const bar = document.createElement("span");
    bar.className = "chart-bar";
    bar.style.setProperty("--h", String(d.words / peak));
    const label = document.createElement("span");
    label.className = "chart-label";
    label.textContent = d.label;
    col.append(bar, label);
    bars.appendChild(col);
  });
  chart.append(chartTitle, bars);

  // Streak of consecutive days ending today or yesterday.
  let streak = 0;
  const cursor = new Date(); cursor.setHours(0, 0, 0, 0);
  if (!perDay.has(dayKey(cursor))) cursor.setDate(cursor.getDate() - 1);
  while (perDay.has(dayKey(cursor))) { streak++; cursor.setDate(cursor.getDate() - 1); }
  const hours = new Array(24).fill(0);
  items.forEach((i) => { hours[new Date(i.timestamp * 1000).getHours()] += 1; });
  const busiest = hours.indexOf(Math.max(...hours));
  const longest = items.reduce((m, i) => Math.max(m, i.word_count), 0);
  const hourLabel = new Date(2000, 0, 1, busiest).toLocaleTimeString([], { hour: "numeric" });

  const facts = document.createElement("dl");
  facts.className = "insight-facts";
  for (const [term, value] of [
    ["Speaking pace", pace ? `${pace} words per minute` : "—"],
    ["Average dictation", `${Math.round(words / items.length)} words`],
    ["Longest dictation", `${longest.toLocaleString()} words`],
    ["Most active hour", hourLabel],
    ["Current streak", `${streak} day${streak === 1 ? "" : "s"}`],
  ]) {
    const row = document.createElement("div");
    const dt = document.createElement("dt"); dt.textContent = term;
    const dd = document.createElement("dd"); dd.textContent = value;
    row.append(dt, dd);
    facts.appendChild(row);
  }
  root.append(summary, note, chart, facts);
}

// ── Startup ───────────────────────────────────────────────────────────────

function init() {
  renderIcons();
  initSegmented();
  const title = document.getElementById("home-title");
  if (title) title.textContent = greeting();
  void renderHotkey();
  requestAnimationFrame(() => { moveNavMarker(); syncSettingsMarker(); document.documentElement.classList.add("markers-ready"); });
  new ResizeObserver(() => { moveNavMarker(); syncSettingsMarker(); }).observe(document.body);
  window.addEventListener("onyx:history", (e) => {
    const items = ((e as CustomEvent<{ items: Item[] }>).detail?.items) || [];
    renderRecent(items);
    renderInsights(items);
    renderIcons();
  });
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
else init();
