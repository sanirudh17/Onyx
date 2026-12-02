// Keycaps, the Shortcut mode picker and the Sounds picker. Settings state
// stays in main.ts; these take getters and setters.
import { invoke } from "@tauri-apps/api/core";
import { icon } from "./refresh";

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text = "") => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text) node.textContent = text;
  return node;
};

// ── Keycaps ───────────────────────────────────────────────────────────────

const KEY_NAMES: Record<string, string> = {
  CmdOrCtrl: "Ctrl", Control: "Ctrl", Super: "Win", Meta: "Win", Command: "Win", Cmd: "Ctrl",
  ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Escape: "Esc",
};

/** Render an accelerator such as "CmdOrCtrl+Shift+Space" as raised keycaps. */
export function renderKeycaps(target: HTMLElement, accel: string, empty = "Not set", live = false) {
  target.replaceChildren();
  target.classList.add("keycaps");
  const keys = accel.split("+").map((k) => k.trim()).filter(Boolean);
  target.classList.toggle("is-empty", keys.length === 0);
  if (keys.length === 0) { target.appendChild(el("span", "keycaps-empty", empty)); return; }
  keys.forEach((key, i) => {
    const cap = el("kbd", "keycap", KEY_NAMES[key] || key.replace(/^Key/, "").replace(/^Digit/, ""));
    if (key === "…") cap.classList.add("keycap-waiting");
    if (live && i === keys.length - 1 && key !== "…") cap.classList.add("keycap-pressed");
    target.appendChild(cap);
  });
  target.setAttribute("aria-label", keys.map((k) => KEY_NAMES[k] || k).join(" + "));
}

// ── Shared picker dialog behaviour ────────────────────────────────────────

function wireDialog(dialog: HTMLDialogElement) {
  dialog.querySelectorAll<HTMLButtonElement>("[data-close]").forEach((b) => b.addEventListener("click", () => dialog.close()));
  // Click on the backdrop closes.
  dialog.addEventListener("click", (e) => {
    if (e.target !== dialog) return;
    const r = dialog.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dialog.close();
  });
}

/** Arrow keys move between options in a radiogroup; Enter/Space choose. */
function wireRadioKeys(list: HTMLElement) {
  list.addEventListener("keydown", (e) => {
    const rows = [...list.querySelectorAll<HTMLElement>("[role=radio]")];
    const index = rows.indexOf(document.activeElement as HTMLElement);
    if (index < 0) return;
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (step) { e.preventDefault(); rows[(index + step + rows.length) % rows.length].focus(); }
  });
}

// ── Shortcut mode ─────────────────────────────────────────────────────────
// Four inline choices. Each shows a tiny key being pressed and a light that
// is on while Onyx listens, so the difference reads without a legend.

interface ModeOption { id: string; title: string; hint: string; summary: string }
export const SHORTCUT_MODES: ModeOption[] = [
  { id: "toggle", title: "Tap", hint: "Tap to start, tap again to paste", summary: "Tap to start, tap again to paste" },
  { id: "push-to-talk", title: "Hold", hint: "Hold to talk, let go to paste", summary: "Hold to talk, let go to paste" },
  { id: "double-tap", title: "Double-tap", hint: "Double-tap to start, tap to paste", summary: "Double-tap to start, tap once to paste" },
  { id: "hold-or-double-tap", title: "Both", hint: "Hold, or double-tap for hands-free", summary: "Hold for a quick note, or double-tap for hands-free" },
];

export function initShortcutModePicker(opts: { get: () => string; set: (mode: string) => void; hotkey: () => string }) {
  const group = document.getElementById("shortcut-mode-list");
  const hint = document.getElementById("shortcut-mode-hint");
  if (!group) return { refresh() {} };
  const buttons = [...group.querySelectorAll<HTMLButtonElement>("[data-mode]")];
  const refresh = () => {
    const current = SHORTCUT_MODES.find((m) => m.id === opts.get()) || SHORTCUT_MODES[0];
    for (const b of buttons) {
      const on = b.dataset.mode === current.id;
      b.classList.toggle("active", on);
      b.setAttribute("aria-checked", String(on));
      b.tabIndex = on ? 0 : -1;
    }
    if (hint) hint.textContent = `${current.summary}.`;
  };
  for (const b of buttons) b.addEventListener("click", () => {
    if (opts.get() !== b.dataset.mode) { opts.set(b.dataset.mode || "toggle"); refresh(); }
  });
  wireRadioKeys(group);
  return { refresh };
}

// ── Sounds ────────────────────────────────────────────────────────────────

interface SoundOption { id: string; title: string; hint: string }
export const SOUND_PRESETS: SoundOption[] = [
  { id: "click", title: "Click", hint: "A light, crisp key: down to start, up to stop" },
  { id: "thock", title: "Thock", hint: "A deep, cushioned key with a round bottom" },
  { id: "classic", title: "Classic", hint: "A firm office-keyboard clack" },
  { id: "soft", title: "Soft", hint: "A muted fingertip tap on a desk" },
  { id: "off", title: "None", hint: "Dictate in silence" },
];

export function soundSummary(theme: string, volume: number) {
  const preset = SOUND_PRESETS.find((p) => p.id === theme) || SOUND_PRESETS[0];
  return preset.id === "off" ? "Off" : `${preset.title} · ${volume}%`;
}

export function initSoundsPicker(opts: { get: () => { theme: string; volume: number }; set: (theme: string, volume: number) => void }) {
  const dialog = document.getElementById("sounds-dialog") as HTMLDialogElement | null;
  const list = document.getElementById("sound-list");
  const slider = document.getElementById("sound-volume") as HTMLInputElement | null;
  const output = document.getElementById("sound-volume-value");
  const button = document.getElementById("sounds-btn");
  if (!dialog || !list || !slider || !output || !button) return { refresh() {} };
  wireDialog(dialog);
  wireRadioKeys(list);

  let previewTimer = 0;
  const preview = (theme: string, volume: number) => {
    clearTimeout(previewTimer);
    void invoke("preview_sound", { theme, volume, kind: "start" }).catch(() => {});
    previewTimer = window.setTimeout(() => void invoke("preview_sound", { theme, volume, kind: "stop" }).catch(() => {}), 520);
  };

  const paintSlider = () => {
    slider.style.setProperty("--fill", `${slider.value}%`);
    output.textContent = `${slider.value}%`;
  };

  const refresh = () => {
    const { theme, volume } = opts.get();
    const value = document.getElementById("sounds-value");
    if (value) value.textContent = soundSummary(theme, volume);
    slider.value = String(volume);
    slider.disabled = theme === "off";
    paintSlider();
    list.querySelectorAll<HTMLElement>("[role=radio]").forEach((row) => {
      const on = row.dataset.sound === theme;
      row.setAttribute("aria-checked", String(on));
      row.tabIndex = on ? 0 : -1;
    });
  };

  const build = () => {
    list.replaceChildren();
    for (const preset of SOUND_PRESETS) {
      const row = el("div", "picker-row sound-row");
      row.setAttribute("role", "radio");
      row.dataset.sound = preset.id;
      const check = el("span", "picker-check");
      check.appendChild(icon("Tick02Icon", 14));
      const text = el("div", "picker-text");
      text.append(el("span", "picker-title", preset.title), el("span", "picker-hint", preset.hint));
      row.append(check, text);
      if (preset.id !== "off") {
        const play = el("button", "icon-btn sound-play") as HTMLButtonElement;
        play.type = "button";
        play.title = `Play ${preset.title}`;
        play.setAttribute("aria-label", `Play ${preset.title}`);
        play.tabIndex = -1;
        play.appendChild(icon("PlayIcon", 13));
        play.addEventListener("click", (e) => { e.stopPropagation(); preview(preset.id, Number(slider.value) || 50); });
        row.appendChild(play);
      }
      const choose = () => {
        const volume = Number(slider.value) || 50;
        opts.set(preset.id, volume);
        refresh();
        if (preset.id !== "off") preview(preset.id, volume);
      };
      row.addEventListener("click", choose);
      row.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); choose(); } });
      list.appendChild(row);
    }
    refresh();
  };

  slider.addEventListener("input", paintSlider);
  slider.addEventListener("change", () => {
    const volume = Number(slider.value);
    const { theme } = opts.get();
    opts.set(theme, volume);
    refresh();
    if (theme !== "off") preview(theme, volume);
  });

  button.addEventListener("click", () => {
    build();
    dialog.showModal();
    list.querySelector<HTMLElement>("[aria-checked=true]")?.focus();
  });
  // main.ts calls refresh() once settings have loaded.
  return { refresh };
}
