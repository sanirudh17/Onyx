// Interface layer for the refreshed window: icons, gliding selection markers,
// recordings, the Home overview, History detail and Insights. Settings
// behaviour stays in main.ts; this module renders and animates.
import { invoke } from "@tauri-apps/api/core";
import { renderKeycaps, SHORTCUT_MODES } from "./pickers";
import {
  Home03Icon, TimeHalfPassIcon, Clock01Icon, Analytics01Icon, SparklesIcon, AudioWave01Icon, Mic02Icon, BookOpen01Icon,
  Note01Icon, Settings02Icon, SidebarLeft01Icon, Search01Icon, ArrowRight01Icon, PlayIcon, PauseIcon,
  Copy01Icon, Tick02Icon, PencilEdit02Icon, Delete02Icon, ChartIncreaseIcon, FlashIcon, Clock04Icon,
  Calendar03Icon, AudioWave02Icon, CpuIcon, Mic01Icon, CloudIcon, LaptopIcon, Mail01Icon, BubbleChatIcon,
  LeftToRightListBulletIcon, ArrowShrink02Icon, Undo02Icon, InformationCircleIcon, FileBracesIcon, FileTextIcon, Download04Icon, ArrowDown01Icon,
} from "@hugeicons/core-free-icons";

type IconNode = [string, Record<string, string | number>][];
const ICONS = {
  Home03Icon, TimeHalfPassIcon, Clock01Icon, Analytics01Icon, SparklesIcon, AudioWave01Icon, Mic02Icon, BookOpen01Icon,
  Note01Icon, Settings02Icon, SidebarLeft01Icon, Search01Icon, ArrowRight01Icon, PlayIcon, PauseIcon,
  Copy01Icon, Tick02Icon, PencilEdit02Icon, Delete02Icon, ChartIncreaseIcon, FlashIcon, Clock04Icon,
  Calendar03Icon, AudioWave02Icon, CpuIcon, Mic01Icon, CloudIcon, LaptopIcon, Mail01Icon, BubbleChatIcon,
  LeftToRightListBulletIcon, ArrowShrink02Icon, Undo02Icon, InformationCircleIcon, FileBracesIcon, FileTextIcon, Download04Icon, ArrowDown01Icon,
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

interface ThumbPlan {
  group: HTMLElement;
  nextTop: string | null;
  thumb: HTMLElement | null;
  hide: boolean;
  width: string;
  transform: string;
}

/**
 * Batch-measure and apply pixel-snapped positions for segmented controls and
 * their active highlight thumbs. Reading all geometry before writing any style
 * eliminates layout thrashing when multiple controls become visible on a tab
 * switch.
 */
function snapGroups(groups: Iterable<HTMLElement>, snapTop: boolean) {
  const dpr = window.devicePixelRatio || 1;
  const snap = (v: number) => Math.round(v * dpr) / dpr;
  const plans: ThumbPlan[] = [];

  // Pass 1: Read all layout geometry while the tree is clean (zero writes).
  for (const group of groups) {
    if (!group.offsetParent) continue;
    const gRect = group.getBoundingClientRect();
    let nextTop: string | null = null;
    if (snapTop) {
      const curTop = parseFloat(group.style.top) || 0;
      const naturalTop = (gRect.top - curTop) * dpr;
      const frac = naturalTop - Math.round(naturalTop);
      nextTop = Math.abs(frac) > 0.01 ? `${-frac / dpr}px` : "";
    }
    const thumb = group.querySelector<HTMLElement>(":scope > .seg-thumb, :scope > .settings-tab-marker");
    if (!thumb) {
      if (snapTop) plans.push({ group, nextTop, thumb: null, hide: false, width: "", transform: "" });
      continue;
    }
    const active = group.querySelector<HTMLElement>(":scope > .toggle-btn.active, :scope > .settings-tab.active");
    if (!active) {
      plans.push({ group, nextTop, thumb, hide: true, width: "", transform: "" });
      continue;
    }
    const r = active.getBoundingClientRect();
    if (r.width === 0) {
      plans.push({ group, nextTop, thumb, hide: true, width: "", transform: "" });
      continue;
    }
    const border = parseFloat(getComputedStyle(group).borderLeftWidth) || 0;
    plans.push({
      group,
      nextTop,
      thumb,
      hide: false,
      width: `${snap(r.width)}px`,
      transform: `translateX(${snap(r.left - gRect.left - border)}px)`,
    });
  }

  // Pass 2: Apply only changed styles (zero reads).
  const releaseMotion: HTMLElement[] = [];
  for (const p of plans) {
    if (p.nextTop !== null) {
      if (p.group.style.translate) p.group.style.translate = "";
      if (p.group.style.top !== p.nextTop) p.group.style.top = p.nextTop;
    }
    if (!p.thumb) continue;
    if (p.hide) {
      if (p.thumb.style.opacity !== "0") p.thumb.style.opacity = "0";
      continue;
    }
    if (p.thumb.style.opacity !== "1") p.thumb.style.opacity = "1";
    if (p.thumb.style.width !== p.width) p.thumb.style.width = p.width;
    if (p.thumb.style.height) p.thumb.style.height = "";
    if (p.thumb.style.transform !== p.transform) p.thumb.style.transform = p.transform;
    if (p.group.classList.contains("no-motion")) releaseMotion.push(p.group);
  }
  if (releaseMotion.length) {
    requestAnimationFrame(() => releaseMotion.forEach((g) => g.classList.remove("no-motion")));
  }
}

function placeThumb(group: HTMLElement) {
  snapGroups([group], false);
}

function initSegmented() {
  const resize = new ResizeObserver((entries) => {
    const visible: HTMLElement[] = [];
    for (const e of entries) {
      if (e.contentRect.width > 0) visible.push(e.target as HTMLElement);
    }
    if (visible.length) snapGroups(visible, false);
  });
  const groups = document.querySelectorAll<HTMLElement>(".toggle-group");
  const added: HTMLElement[] = [];
  groups.forEach((group) => {
    if (group.querySelector(":scope > .seg-thumb")) return;
    const thumb = el("span", "seg-thumb");
    thumb.setAttribute("aria-hidden", "true");
    group.prepend(thumb);
    group.classList.add("has-thumb", "no-motion");
    added.push(group);
    new MutationObserver(() => {
      if (group.offsetParent) placeThumb(group);
    }).observe(group, { subtree: true, attributes: true, attributeFilter: ["class"] });
    resize.observe(group);
  });
  const settingsBar = document.querySelector<HTMLElement>(".settings-tabs");
  if (settingsBar) settingsBar.classList.add("no-motion");
  if (added.length) snapGroups(added, false);
}

export function moveNavMarker() {
  const nav = document.getElementById("sidebar-nav");
  const marker = nav?.querySelector<HTMLElement>(".nav-marker");
  const active = nav?.querySelector<HTMLElement>(".nav-item.active");
  if (!nav || !marker || !active) return;
  const nr = nav.getBoundingClientRect();
  const ar = active.getBoundingClientRect();
  if (ar.height === 0) return;
  const dpr = window.devicePixelRatio || 1;
  const snap = (v: number) => Math.round(v * dpr) / dpr;
  const top = snap(ar.top) - snap(nr.top);
  const height = snap(ar.bottom) - snap(ar.top);
  const nextTransform = `translateY(${top}px)`;
  const nextHeight = `${height}px`;
  if (marker.style.transform !== nextTransform) marker.style.transform = nextTransform;
  if (marker.style.height !== nextHeight) marker.style.height = nextHeight;
}

export function syncSettingsMarker() {
  const bar = document.querySelector<HTMLElement>(".settings-tabs");
  if (!bar || !bar.offsetParent) return;
  snapGroups([bar], false);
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
const MAX_CACHED_CLIPS = 12;
const clips = new Map<string, { url: string }>();
const pendingClips = new Map<string, Promise<{ url: string }>>();

/**
 * A recording's waveform outline (140 bars) and length, computed natively.
 * The page used to download and decode the whole recording before it could
 * draw, which left the waveform blank for about half a second after a click.
 * Outlines are cached, and fetched ahead when the pointer rests on a row.
 */
const outlines = new Map<string, { peaks: number[]; seconds: number }>();
const pendingOutlines = new Map<string, Promise<{ peaks: number[]; seconds: number }>>();
function loadOutline(id: string) {
  const cached = outlines.get(id);
  if (cached) return Promise.resolve(cached);
  let pending = pendingOutlines.get(id);
  if (!pending) {
    pending = invoke<[number[], number]>("history_audio_peaks", { id })
      .then(([peaks, seconds]) => { const o = { peaks, seconds }; outlines.set(id, o); return o; })
      .finally(() => pendingOutlines.delete(id));
    pendingOutlines.set(id, pending);
  }
  return pending;
}
/** Warm the outline for a dictation that is about to be opened. */
export function prefetchRecording(id: string) {
  if (audioIds.has(id) && !outlines.has(id)) void loadOutline(id).catch(() => {});
}

/** Fetch a kept recording once and cache its object URL with bounded LRU eviction. */
function loadClip(id: string) {
  const cached = clips.get(id);
  if (cached) {
    clips.delete(id);
    clips.set(id, cached);
    return Promise.resolve(cached);
  }
  let pending = pendingClips.get(id);
  if (!pending) {
    pending = invoke<ArrayBuffer>("history_audio", { id })
      .then((bytes) => {
        const clip = { url: URL.createObjectURL(new Blob([bytes], { type: "audio/wav" })) };
        const existing = clips.get(id);
        if (existing) {
          URL.revokeObjectURL(clip.url);
          return existing;
        }
        if (clips.size >= MAX_CACHED_CLIPS) {
          for (const [oldId, oldClip] of clips) {
            if (oldId === playerId) continue;
            clips.delete(oldId);
            URL.revokeObjectURL(oldClip.url);
            break;
          }
        }
        clips.set(id, clip);
        return clip;
      })
      .finally(() => pendingClips.delete(id));
    pendingClips.set(id, pending);
  }
  return pending;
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
  let lastPlaying: boolean | null = null;
  let lastProgress = "";
  const paint = () => {
    if (!button.isConnected) { listeners.delete(paint); return; }
    const playing = isPlaying(id);
    if (playing !== lastPlaying) {
      lastPlaying = playing;
      button.classList.toggle("playing", playing);
      button.setAttribute("aria-label", playing ? "Pause recording" : "Play recording");
      button.title = playing ? "Pause" : "Play recording";
      button.replaceChildren(icon(playing ? "PauseIcon" : "PlayIcon", 14));
    }
    const progress = String(progressOf(id));
    if (progress !== lastProgress) {
      lastProgress = progress;
      button.style.setProperty("--progress", progress);
    }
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
  // A cached outline draws on the very first frame; otherwise a flat
  // placeholder shows for the few milliseconds the native outline takes.
  const known = outlines.get(id);
  let peaks: number[] = known ? known.peaks : new Array(140).fill(0.12);
  let seconds = known ? known.seconds : fallbackSeconds;
  let cachedTheme: string | undefined;
  let playedColor = "#5e6ad2";
  let restColor = "rgba(255,255,255,0.22)";
  let lastTimeText = time.textContent || "";
  let lastAriaVal = "";
  let resizeObserver: ResizeObserver | null = null;
  const draw = () => {
    if (!canvas.isConnected) {
      listeners.delete(draw);
      resizeObserver?.disconnect();
      return;
    }
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h) return;
    const dpr = window.devicePixelRatio || 1;
    const targetW = Math.round(w * dpr), targetH = Math.round(h * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) { canvas.width = targetW; canvas.height = targetH; }
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const theme = document.documentElement.dataset.theme ?? "";
    if (theme !== cachedTheme) {
      cachedTheme = theme;
      const styles = getComputedStyle(canvas);
      playedColor = styles.getPropertyValue("--wave-played").trim() || "#5e6ad2";
      restColor = styles.getPropertyValue("--wave-rest").trim() || "rgba(255,255,255,0.22)";
    }
    const progress = progressOf(id);
    const gap = 1.5, bar = Math.max(1, (w - gap * (peaks.length - 1)) / peaks.length);
    const radius = Math.min(bar / 2, 1.5);
    const split = Math.floor(progress * peaks.length + 0.5);
    const drawRange = (from: number, to: number, color: string) => {
      if (from >= to) return;
      ctx.fillStyle = color;
      ctx.beginPath();
      for (let i = from; i < to; i++) {
        const x = i * (bar + gap);
        const bh = Math.max(2, peaks[i] * (h - 4));
        ctx.roundRect(x, (h - bh) / 2, bar, bh, radius);
      }
      ctx.fill();
    };
    const clampedSplit = Math.max(0, Math.min(peaks.length, split));
    drawRange(0, clampedSplit, playedColor);
    drawRange(clampedSplit, peaks.length, restColor);
    const current = playerId === id && player ? player.currentTime : 0;
    const nextTime = `${clock(current)} / ${clock(seconds)}`;
    if (nextTime !== lastTimeText) { lastTimeText = nextTime; time.textContent = nextTime; }
    const nextAria = String(Math.round(progress * 100));
    if (nextAria !== lastAriaVal) { lastAriaVal = nextAria; canvas.setAttribute("aria-valuenow", nextAria); }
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
  // Only the outline is needed to draw; the audio itself loads on Play.
  if (!known) loadOutline(id).then((o) => { peaks = o.peaks; seconds = o.seconds; draw(); }).catch(() => wrap.classList.add("unavailable"));
  resizeObserver = new ResizeObserver(draw);
  resizeObserver.observe(canvas);
  return wrap;
}

// ── Shared helpers over history ───────────────────────────────────────────

interface Item {
  id: string; timestamp: number; text: string; duration_secs: number; word_count: number;
  raw_text?: string; app?: string; engine?: string; processing?: string; processing_ms?: number;
}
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

// ── Home ──────────────────────────────────────────────────────────────────

function dayLabel(seconds: number): string {
  const date = new Date(seconds * 1000);
  const today = new Date();
  if (date.toDateString() === today.toDateString()) return date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const yesterday = new Date(today); yesterday.setDate(today.getDate() - 1);
  if (date.toDateString() === yesterday.toDateString()) return "Yesterday";
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function renderHome(items: Item[]) {
  const list = document.getElementById("home-recent-list");
  if (!list) return;
  list.replaceChildren();
  if (items.length === 0) {
    const empty = el("div", "home-empty");
    empty.append(el("p", "home-empty-title", "Nothing dictated yet"), el("p", "home-empty-hint", "Press your shortcut in any app, speak, and the text appears there. It is kept here too."));
    list.appendChild(empty);
    return;
  }
  for (const item of items.slice(0, 40)) {
    const row = el("div", "recent-row");
    const when = el("span", "recent-time", dayLabel(item.timestamp));
    when.title = new Date(item.timestamp * 1000).toLocaleString();
    const text = el("p", "recent-text", item.text);
    const actions = el("div", "recent-actions");
    if (audioIds.has(item.id)) actions.appendChild(playButton(item.id));
    actions.append(copyButton(item.text), iconButton("Delete02Icon", "Delete", () => bridge()?.delete(item.id), "danger"));
    row.append(when, text, actions);
    row.addEventListener("dblclick", () => {
      window.dispatchEvent(new CustomEvent("onyx:show-page", { detail: "history" }));
      window.dispatchEvent(new CustomEvent("onyx:select-history", { detail: item.id }));
    });
    list.appendChild(row);
  }
}

interface SettingsView {
  hotkey: string; engine: string; parakeetModel: string; cohereModel: string; localCleanup?: boolean; aiEnabled: boolean;
  aiProvider: string; geminiModel: string; aiModel: string; localModel: string; recordingMode: string;
}
async function renderSetup() {
  const caps = document.getElementById("home-hotkey");
  const modeNode = document.getElementById("home-mode");
  const engineNode = document.getElementById("home-engine");
  const cleanupNode = document.getElementById("home-cleanup");
  if (!caps && !modeNode && !engineNode && !cleanupNode) return;
  let s: SettingsView;
  try { s = await invoke<SettingsView>("get_settings"); } catch { return; }
  if (caps) renderKeycaps(caps, s.hotkey || "CmdOrCtrl+Shift+Space");
  const engine = s.engine === "parakeet" ? `Parakeet ${s.parakeetModel === "v3-gguf" ? "TDT v3" : "Unified English"}`
    : s.engine === "cohere" ? (s.cohereModel === "2.0-nano" ? "Cohere Transcribe 2 Nano" : "Cohere Transcribe 2") : s.engine === "cloud" ? "Groq cloud" : "Whisper";
  const cleanup = !s.aiEnabled ? (s.localCleanup !== false ? "Local cleanup" : "Standard cleanup") : s.aiProvider === "local" ? "On-device AI cleanup"
    : s.aiProvider === "gemini" ? "Gemini cleanup" : "Groq cleanup";
  const mode = SHORTCUT_MODES.find((m) => m.id === s.recordingMode) || SHORTCUT_MODES[2];
  if (modeNode) modeNode.textContent = mode.hint;
  if (engineNode) engineNode.textContent = engine;
  if (cleanupNode) cleanupNode.textContent = cleanup;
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
    pane.appendChild(el("p", "empty-note", "Select a dictation to read it here."));
    return;
  }
  pane.classList.remove("empty");
  const when = new Date(item.timestamp * 1000);
  const head = el("header", "detail-head");
  const titles = el("div");
  const ago = Date.now() / 1000 - item.timestamp;
  const agoText = ago < 60 ? "Just now" : ago < 3600 ? `${Math.floor(ago / 60)} min ago` : ago < 86400 ? `${Math.floor(ago / 3600)} h ago` : `${Math.floor(ago / 86400)} d ago`;
  const sub = el("p", "detail-sub", `${agoText} · ${when.toLocaleString(undefined, { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}`);
  titles.append(el("h3", "detail-title", "Dictation"), sub);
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
  if (audioIds.has(item.id)) pane.appendChild(waveformPlayer(item.id, item.duration_secs));
  pane.appendChild(body);
  if (item.raw_text && item.raw_text.trim() !== item.text.trim()) {
    const raw = el("section", "detail-raw");
    raw.append(el("h4", "detail-label", "Raw transcript"), el("p", "detail-raw-text", item.raw_text));
    pane.appendChild(raw);
  }
  pane.appendChild(facts(item));
}

function facts(item: Item): HTMLElement {
  const table = el("dl", "detail-facts");
  // Every dictation shows the same rows. Details Onyx started recording later
  // are marked as such on older dictations rather than leaving rows out.
  const row = (label: string, value: string | undefined) => {
    const line = el("div", "fact");
    const dd = el("dd", value ? "" : "fact-missing", value || "Not recorded");
    if (!value) dd.title = "Onyx records this for dictations made since this update.";
    line.append(el("dt", "", label), dd);
    table.appendChild(line);
  };
  const pace = item.duration_secs > 1 ? Math.round(item.word_count / (item.duration_secs / 60)) : 0;
  const kept = new Date((item.timestamp + 7 * 86400) * 1000);
  row("Application", item.app);
  row("Processing", item.processing);
  row("Speech model", item.engine);
  row("Length", [`${item.word_count.toLocaleString()} words`, clock(item.duration_secs), pace ? `${pace} wpm` : ""].filter(Boolean).join(" · "));
  row("Latency", item.processing_ms ? `${item.processing_ms.toLocaleString()} ms from release to text` : undefined);
  row("Recording", audioIds.has(item.id) ? `Kept until ${kept.toLocaleDateString(undefined, { month: "short", day: "numeric" })}` : "Not kept");
  return table;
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
  // Reductions, not Math.max(...spread): safe however long the history is.
  const mostWords = items.reduce((m, i) => Math.max(m, i.word_count), 0);
  const dayTotals = [...perDay.values()];
  const mostDayWords = dayTotals.reduce((m, d) => Math.max(m, d.words), 0);
  const mostDayCount = dayTotals.reduce((m, d) => Math.max(m, d.count), 0);
  for (const [glyph, value, label] of [
    ["AudioWave02Icon", mostWords.toLocaleString(), "words in one dictation"],
    ["ChartIncreaseIcon", mostDayWords.toLocaleString(), "words in a day"],
    ["FlashIcon", String(mostDayCount), "dictations in a day"],
    ["Clock04Icon", `${hourLabel(busiest)}–${hourLabel((busiest + 1) % 24)}`, "when you dictate most"],
  ]) {
    const tile = el("div", "best-tile");
    const mark = el("span", "best-icon"); mark.appendChild(icon(glyph, 16));
    tile.append(mark, el("span", "best-value", value), el("span", "best-label", label));
    tiles.appendChild(tile);
  }
  bests.appendChild(tiles);

  // Last 30 days: words per day as plain bars, today on the right.
  const activity = el("section", "insight-activity");
  const head = el("div", "activity-head");
  // Longest run of consecutive days, over the whole history (not a fixed
  // look-back window).
  const longest = (() => {
    const starts = [...new Set(items.map((i) => { const d = new Date(i.timestamp * 1000); d.setHours(0, 0, 0, 0); return d.getTime(); }))].sort((a, b) => a - b);
    let best = 0, run = 0, previous: Date | null = null;
    for (const t of starts) {
      const day = new Date(t);
      const next = previous ? new Date(previous) : null;
      next?.setDate(next.getDate() + 1);
      run = next && dayKey(next) === dayKey(day) ? run + 1 : 1;
      best = Math.max(best, run);
      previous = day;
    }
    return best;
  })();
  const streak = streakOf(items);
  head.append(el("h3", "subsection-title", "Last 30 days"),
    el("span", "activity-meta", `${streak} day streak · longest ${longest}`));
  const days: { date: Date; words: number; count: number }[] = [];
  for (let n = 29; n >= 0; n--) {
    const date = new Date(); date.setHours(0, 0, 0, 0); date.setDate(date.getDate() - n);
    const day = perDay.get(dayKey(date));
    days.push({ date, words: day?.words || 0, count: day?.count || 0 });
  }
  const topDay = Math.max(1, ...days.map((d) => d.words));
  const total30 = days.reduce((n, d) => n + d.words, 0);
  const bars30 = el("div", "day-bars");
  bars30.setAttribute("role", "img");
  bars30.setAttribute("aria-label", `${total30.toLocaleString()} words over the last 30 days`);
  days.forEach((d, i) => {
    const bar = el("span", "day-bar" + (i === days.length - 1 ? " today" : "") + (d.words ? "" : " empty"));
    bar.style.setProperty("--h", String(d.words / topDay));
    bar.title = `${d.date.toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" })}: ${d.words ? `${d.words.toLocaleString()} words` : "no dictation"}`;
    bars30.appendChild(bar);
  });
  const dayAxis = el("div", "hour-axis");
  const fmt = (d: Date) => d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
  dayAxis.append(el("span", "", fmt(days[0].date)), el("span", "", fmt(days[15].date)), el("span", "", "Today"));
  const sum = el("p", "activity-sum", `${total30.toLocaleString()} words · ${days.filter((d) => d.count).length} of 30 days`);
  activity.append(head, bars30, dayAxis, sum);

  // When in the day: the 24 hours as four parts of the day, each hour a
  // cell shaded by how often you dictate then.
  const rhythm = el("section", "insight-hours");
  const parts = [["Night", 0], ["Morning", 6], ["Afternoon", 12], ["Evening", 18]] as const;
  const partTotals = parts.map(([, from]) => hours.slice(from, from + 6).reduce((n, v) => n + v, 0));
  const topPart = parts[partTotals.indexOf(Math.max(...partTotals))][0].toLowerCase();
  rhythm.append(el("h3", "subsection-title", "When you dictate"),
    el("p", "activity-sum", `Mostly in the ${topPart}, busiest ${hourLabel(busiest)}–${hourLabel((busiest + 1) % 24)}`));
  const clock = el("div", "hour-grid");
  clock.setAttribute("role", "img");
  clock.setAttribute("aria-label", `Most dictation happens around ${hourLabel(busiest)}`);
  const top = Math.max(1, ...hours);
  for (const [name, from] of parts) {
    clock.appendChild(el("span", "hour-part", name));
    for (let h = from; h < from + 6; h++) {
      const cell = el("span", "hour-cell" + (h === busiest ? " peak" : "") + (hours[h] ? "" : " none"), hourLabel(h).replace(/\s?(AM|PM|am|pm)/, "").trim());
      cell.style.setProperty("--level", String(0.12 + 0.88 * Math.sqrt(hours[h] / top)));
      cell.title = `${hourLabel(h)}: ${hours[h]} dictation${hours[h] === 1 ? "" : "s"}`;
      clock.appendChild(cell);
    }
  }
  rhythm.append(clock);

  const row = el("div", "insight-row");
  row.append(activity, rhythm);
  root.append(lead, bests, row);
}

let lastInsightItems: Item[] = [];
let insightsHistoryVersion = 0;
let insightsRenderedVersion = -1;
let insightsRenderedDay = "";
let lastSnappedDpr = 0;

function syncInsightsIfVisible() {
  const section = document.getElementById("section-insights");
  if (!section?.classList.contains("active")) return;
  const today = dayKey(new Date());
  if (insightsRenderedVersion === insightsHistoryVersion && insightsRenderedDay === today) return;
  renderInsights(lastInsightItems);
  renderIcons(document.getElementById("insights-root") || undefined);
  insightsRenderedVersion = insightsHistoryVersion;
  insightsRenderedDay = today;
}

// ── Startup ───────────────────────────────────────────────────────────────

/**
 * Segmented controls on whole device pixels. At fractional display scales
 * (125%), a 26px control is 32.5 device pixels and usually starts mid-pixel,
 * so its highlight and its label round in different directions and the label
 * looks a pixel high or low depending on where the control sits. Heights and
 * padding are set to whole device pixels (an even height, so the 12-row cap
 * band can sit exactly centred), and each control is shifted by its sub-pixel
 * remainder so it starts on a pixel row.
 */
function snapSegmented() {
  const dpr = window.devicePixelRatio || 1;
  if (dpr !== lastSnappedDpr) {
    lastSnappedDpr = dpr;
    const root = document.documentElement.style;
    const height = Math.round((26 * dpr) / 2) * 2 / dpr;
    root.setProperty("--seg-h", `${height}px`);
    root.setProperty("--seg-pad", `${Math.round(3 * dpr) / dpr}px`);
    root.setProperty("--seg-nudge", `${SEG_NUDGE_DEVICE_PX / dpr}px`);
    root.setProperty("--seg-tab-nudge", `${2 / dpr}px`);
  }
  // Only measure and snap controls inside the active page, and batch all
  // reads before writes via snapGroups so tab switches never thrash layout.
  const activeSection = document.querySelector<HTMLElement>("#content > .content-section.active");
  if (!activeSection) return;
  const groups = activeSection.querySelectorAll<HTMLElement>(".toggle-group, .settings-tabs");
  if (!groups.length) return;
  snapGroups(groups, true);
}
/** Label shift inside a snapped segment, in device pixels (measured). */
// With every control starting on a whole device pixel (see snapSegmented),
// labels land within a third of a device pixel of centre at 125% (measured),
// the closest the baseline grid allows. A nudge only moves them off it.
const SEG_NUDGE_DEVICE_PX = 0;

function init() {
  renderIcons();
  initSegmented();
  void renderSetup();
  window.addEventListener("onyx:hotkey", () => void renderSetup());
  document.querySelectorAll<HTMLElement>("[data-goto]").forEach((button) =>
    button.addEventListener("click", () => window.dispatchEvent(new CustomEvent("onyx:show-page", { detail: button.dataset.goto }))));
  requestAnimationFrame(() => { moveNavMarker(); syncSettingsMarker(); document.documentElement.classList.add("markers-ready"); });
  new ResizeObserver(() => { moveNavMarker(); syncSettingsMarker(); }).observe(document.body);
  const sidebarNav = document.getElementById("sidebar-nav");
  if (sidebarNav) new ResizeObserver(() => moveNavMarker()).observe(sidebarNav);
  const sidebarEl = document.getElementById("sidebar");
  sidebarEl?.addEventListener("transitionend", () => moveNavMarker());
  // Re-snap after layout changes, coalesced to at most one rAF pass per frame.
  let resnapQueued = false;
  const queueResnap = () => {
    if (resnapQueued) return;
    resnapQueued = true;
    requestAnimationFrame(() => { resnapQueued = false; snapSegmented(); });
  };
  queueResnap();
  window.addEventListener("resize", queueResnap);
  window.addEventListener("onyx:page", queueResnap);
  // Pages rearrange after they appear (settings load, rows show or hide,
  // model lists fill in), moving the controls below to fractional positions
  // after the page-switch snap; that left AI and Recording labels a pixel off.
  // Only observe blocks inside sections that actually contain segmented controls.
  const blocks = new ResizeObserver(() => {
    const activeSection = document.querySelector<HTMLElement>("#content > .content-section.active");
    if (activeSection?.querySelector(".toggle-group, .settings-tabs")) queueResnap();
  });
  document.querySelectorAll<HTMLElement>(".content-section").forEach((section) => {
    if (!section.querySelector(".toggle-group, .settings-tabs")) return;
    blocks.observe(section);
    section.querySelectorAll<HTMLElement>(".settings-group, .settings-list, .setting-row, .section-header")
      .forEach((block) => blocks.observe(block));
  });
  document.addEventListener("click", (e) => { if ((e.target as Element)?.closest?.(".settings-tab, .toggle-btn")) queueResnap(); });
  // Scrollbars: shown while an area scrolls, faded 1.5 s after it stops. Only
  // a class on the scroller itself changes (styled through its own
  // ::-webkit-scrollbar pseudo-elements, which nothing inherits), at the
  // start and end of a scroll, never per frame.
  let scrollEnd = 0;
  const hideTimers = new WeakMap<Element, number>();
  document.addEventListener("scroll", (e) => {
    clearTimeout(scrollEnd); scrollEnd = window.setTimeout(queueResnap, 120);
    const el = e.target instanceof Element ? e.target : document.documentElement;
    if (!el.classList.contains("sb-on")) el.classList.add("sb-on");
    clearTimeout(hideTimers.get(el));
    hideTimers.set(el, window.setTimeout(() => el.classList.remove("sb-on"), 1500));
  }, { capture: true, passive: true });
  window.addEventListener("onyx:page", (e) => {
    const page = (e as CustomEvent<string>).detail;
    if (page === "home") void renderSetup();
    // "Today", the streak and the 30-day window depend on the date, not
    // only on history changes: redraw on open only when history or the date changed.
    if (page === "insights") syncInsightsIfVisible();
  });
  window.addEventListener("onyx:history", (e) => {
    const items = ((e as CustomEvent<{ items: Item[] }>).detail?.items) || [];
    renderHome(items);
    renderIcons(document.getElementById("section-home") || undefined);
    lastInsightItems = items;
    insightsHistoryVersion++;
    syncInsightsIfVisible();
  });
  window.addEventListener("onyx:history-select", (e) => renderDetail((e as CustomEvent<Item | null>).detail));
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
else init();
