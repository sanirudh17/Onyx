import { audioIds, refreshAudioIds, moveNavMarker, syncSettingsMarker, icon, prefetchRecording } from "./refresh";
import { renderKeycaps, initShortcutModePicker, initSoundsPicker } from "./pickers";
import { initDictionaryFeature, renderVocabulary, syncLearningSettings, type VocabularyEntry } from "./dictionary";
import { AI_MODEL_DEFAULT, STARTER_AI_MODELS, validAiModelId, replacementAiModel, type AiModelCatalog } from "./ai-models";
import { invoke } from "@tauri-apps/api/core";
import { syncMaterial, waitForMaterial } from "./material";
import { emit, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { save } from "@tauri-apps/plugin-dialog";
import { check as checkForUpdate, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";

interface Settings {
  microphone: string;
  engine: string;
  whisperModel: string;
  whisperAcceleration: string;
  groqApiKey: string;
  recordingMode: string;
  hotkey: string;
  cloudModel: string;
  parakeetModel: string;
  localModelCatalogVersion: number;
  cohereModel: string;
  localCleanup: boolean;
  aiEnabled: boolean;
  aiModel: string;
  writeModel: string;
  aiProfile: string;
  aiPromptFormat: string;
  aiTone: string;
  aiFormat: string;
  aiCustomInstructions: string;
  backgroundMode: boolean;
  autostart: boolean;
  theme: string;
  hotkeySecondary: string;
  secondaryProfile: string;
  autoContextOverride: string;
  appRules: AppRule[];
  dismissedUpdateVersion: string;
  writeEnabled: boolean;
  writeHotkey: string;
  learnFromCorrections: boolean;
  dictionaryCloudHints: boolean;
  learningObservationSeconds: number;
  learningSuggestionSeconds: number;
  learningMaxPhraseChars: number;
  aiProvider: string;
  geminiApiKey: string;
  geminiModel: string;
  aiEditing: string;
  promptModelMode: string;
  promptProvider: string;
  promptAiModel: string;
  promptGeminiModel: string;
  mediaWhileDictating: string;
  localModel: string;
  pasteLastEnabled: boolean;
  pasteLastHotkey: string;
  soundTheme: string;
  soundVolume: number;
  acrylic?: boolean;
  keepRecordings?: boolean;
  skipLongPauses: boolean;
  writeProvider: string;
  writeGeminiModel: string;
}

interface AppRule {
  process_name: string;
  title_contains: string | null;
  category: string;
}

interface RunningApp {
  process_name: string;
  display_name: string;
}

interface TranscriptionItem {
  id: string;
  timestamp: number;
  text: string;
  duration_secs: number;
  word_count: number;
  raw_text?: string;
  app?: string;
  engine?: string;
  processing?: string;
  processing_ms?: number;
}

interface History {
  items: TranscriptionItem[];
}

interface MicDevice {
  name: string;
  is_default: boolean;
}

interface DownloadProgress {
  downloaded: number;
  total: number;
  percent: number;
}

// DOM elements
const statusDot = document.getElementById("status-dot")!;
const statusIndicator = document.getElementById("status-indicator")!;
const statusText = document.getElementById("status-text")!;
const micSelect = document.getElementById("mic-select") as HTMLSelectElement;
const engineLocal = document.getElementById("engine-local")!;
const engineCloud = document.getElementById("engine-cloud")!;
const engineParakeet = document.getElementById("engine-parakeet")!;
const engineCohere = document.getElementById("engine-cohere")!;
const parakeetSettings = document.getElementById("parakeet-settings")!;
const parakeetModelSelect = document.getElementById("parakeet-model-select") as HTMLSelectElement;
const parakeetDownloadBtn = document.getElementById("parakeet-download-btn") as HTMLButtonElement;
const parakeetDeleteBtn = document.getElementById("parakeet-delete-btn") as HTMLButtonElement;
const cohereSettings = document.getElementById("cohere-settings")!;
const cohereModelSelect = document.getElementById("cohere-model-select") as HTMLSelectElement;
const cohereDownloadBtn = document.getElementById("cohere-download-btn") as HTMLButtonElement;
const cohereDeleteBtn = document.getElementById("cohere-delete-btn") as HTMLButtonElement;
const localSettings = document.getElementById("local-settings")!;
const cloudSettings = document.getElementById("cloud-settings")!;
const modelSelect = document.getElementById("model-select") as HTMLSelectElement;
const downloadBtn = document.getElementById("download-btn")!;
const deleteModelBtn = document.getElementById("delete-model-btn") as HTMLButtonElement;
const downloadProgress = document.getElementById("download-progress")!;
const progressFill = document.getElementById("progress-fill")!;
const parakeetDownloadProgress = document.getElementById("parakeet-download-progress")!;
const parakeetProgressFill = document.getElementById("parakeet-progress-fill")!;
const cohereDownloadProgress = document.getElementById("cohere-download-progress")!;
const cohereProgressFill = document.getElementById("cohere-progress-fill")!;
// Each engine owns its own progress bar (a single shared one jumped position when switching
// tabs mid-download). A download is in flight only for the engine whose flag is set; the
// progress event routes to whichever fill is active.
let whisperDownloading = false;
let parakeetDownloading = false;
let cohereDownloading = false;
let activeProgressFill: HTMLElement | null = null;
const groqKey = document.getElementById("groq-key") as HTMLInputElement;
// The same key powers two different features on two different tabs: Cloud transcription
// (Engine) and AI cleanup (AI). It used to live only under the Engine tab's Cloud block,
// which is hidden unless Cloud is the selected engine — so anyone on Local Whisper,
// Parakeet or Cohere could turn AI cleanup on and have nowhere to enter the key it needs. Both inputs
// edit one setting and are mirrored on every keystroke.
const aiGroqKey = document.getElementById("ai-groq-key") as HTMLInputElement;
const writeGroqKey = document.getElementById("write-groq-key") as HTMLInputElement;
const aiKeyMissingNote = document.getElementById("ai-key-missing-note")!;
const engineSetupNote = document.getElementById("engine-setup-note")!;
// Whether the model each local engine is set to use is actually on disk. Cached from the
// last backend check so the setup note can re-render without re-querying.
let whisperModelPresent = false;
let parakeetModelPresent = false;
let cohereModelPresent = false;
const cloudModelSettings = document.getElementById("cloud-model-settings")!;
const modelFast = document.getElementById("model-fast")!;
const modelAccurate = document.getElementById("model-accurate")!;
const aiOff = document.getElementById("ai-off")!;
const aiOn = document.getElementById("ai-on")!;
const bgOff = document.getElementById("bg-off")!;
const bgOn = document.getElementById("bg-on")!;
const autostartOff = document.getElementById("autostart-off")!;
const autostartOn = document.getElementById("autostart-on")!;
const themeLight = document.getElementById("theme-light")!;
const themeDark = document.getElementById("theme-dark")!;
const themeSystem = document.getElementById("theme-system")!;
const clearDataBtn = document.getElementById("clear-data-btn") as HTMLButtonElement;
const clearDataStatus = document.getElementById("clear-data-status")!;
const clearDataDialog = document.getElementById("clear-data-dialog") as HTMLDialogElement;
const clearDataCancel = document.getElementById("clear-data-cancel") as HTMLButtonElement;
const clearDataConfirm = document.getElementById("clear-data-confirm") as HTMLButtonElement;
const clearDataError = document.getElementById("clear-data-error")!;
let clearingData = false;
let currentRecordingState = "Ready";

interface ClearDataReport {
  history_items: number;
  files_removed: number;
  bytes_freed: number;
  warnings: string[];
}

function syncClearDataState() {
  clearDataBtn.disabled = clearingData || currentRecordingState !== "Ready";
  if (currentRecordingState !== "Ready") {
    clearDataStatus.textContent = "Finish your current dictation before clearing data.";
  } else {
    clearDataStatus.textContent = "Remove transcription history, logs, and saved recordings.";
  }
}

clearDataBtn.addEventListener("click", () => {
  clearDataError.textContent = "";
  clearDataError.classList.add("hidden");
  closeAllCustomSelects();
  clearDataDialog.showModal();
  clearDataCancel.focus();
});
clearDataCancel.addEventListener("click", () => clearDataDialog.close());
clearDataDialog.addEventListener("cancel", (event) => {
  if (clearingData) event.preventDefault();
});
clearDataDialog.addEventListener("keydown", (event) => {
  if (event.key !== "Tab") return;
  // Keep keyboard focus inside the destructive confirmation, including when
  // Shift+Tab would otherwise escape to the WebView's host chrome.
  const buttons = [clearDataCancel, clearDataConfirm].filter(button => !button.disabled);
  event.preventDefault();
  if (!buttons.length) return;
  const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
  const next = (current + (event.shiftKey ? -1 : 1) + buttons.length) % buttons.length;
  buttons[next].focus();
});
clearDataDialog.addEventListener("click", (event) => {
  if (clearingData || event.target !== clearDataDialog) return;
  const rect = clearDataDialog.getBoundingClientRect();
  if (event.clientX < rect.left || event.clientX > rect.right
      || event.clientY < rect.top || event.clientY > rect.bottom) clearDataDialog.close();
});
clearDataDialog.addEventListener("close", () => {
  if (!clearDataBtn.disabled) clearDataBtn.focus();
});
clearDataConfirm.addEventListener("click", async () => {
  if (clearingData) return;
  clearingData = true;
  clearDataDialog.setAttribute("aria-busy", "true");
  clearDataConfirm.disabled = clearDataCancel.disabled = true;
  clearDataConfirm.textContent = "Clearing…";
  clearDataError.classList.add("hidden");
  syncClearDataState();
  try {
    const report = await invoke<ClearDataReport>("clear_local_data");
    // Retire delayed delete/undo handlers and in-flight reads of the old history.
    historyEpoch += 1;
    historyLoadGeneration += 1;
    document.querySelectorAll(".undo-toast").forEach(toast => toast.remove());
    cachedHistory = { items: [] };
    await loadHistory(false);
    // Clearing has already succeeded. A failed refresh must not report that the
    // destructive operation failed, and new dictations should still appear.
    loadHistory().catch(error => console.error("History refresh after clearing failed:", error));
    const message = report.warnings.length
      ? `History cleared. Some files could not be removed: ${report.warnings.join("; ")}`
      : "Local data cleared.";
    clearDataDialog.close();
    showToast(message, report.warnings.length ? 10000 : 4000);
  } catch (error) {
    clearDataError.textContent = `Could not clear data. ${String(error)}`;
    clearDataError.classList.remove("hidden");
  } finally {
    clearingData = false;
    clearDataDialog.removeAttribute("aria-busy");
    clearDataConfirm.disabled = clearDataCancel.disabled = false;
    clearDataConfirm.textContent = "Clear data";
    syncClearDataState();
    if (!clearDataDialog.open && !clearDataBtn.disabled) clearDataBtn.focus();
    else if (clearDataDialog.open) clearDataCancel.focus();
  }
});
invoke<string>("get_recording_state").then(state => {
  currentRecordingState = state;
  syncClearDataState();
}).catch(() => {});
const aiModelSelect = document.getElementById("ai-model-select") as HTMLSelectElement;
const aiProfileCleanup = document.getElementById("ai-profile-cleanup")!;
const aiProfilePrompt = document.getElementById("ai-profile-prompt")!;
const aiProfileAuto = document.getElementById("ai-profile-auto")!;
const aiFormatSettings = document.getElementById("ai-format-settings")!;
const autoContextRow = document.getElementById("auto-context-row")!;
const aiOptions = document.getElementById("ai-options")!;
const aiDisabledNote = document.getElementById("ai-disabled-note")!;
const aiToneDefault = document.getElementById("ai-tone-default")!;
const aiToneFormal = document.getElementById("ai-tone-formal")!;
const aiToneCasual = document.getElementById("ai-tone-casual")!;
const aiToneConcise = document.getElementById("ai-tone-concise")!;
const aiStyleDefault = document.getElementById("ai-style-default")!;
const aiStyleBullets = document.getElementById("ai-style-bullets")!;
const aiStyleParagraphs = document.getElementById("ai-style-paragraphs")!;
const aiStyleRaw = document.getElementById("ai-style-raw")!;
const aiCustomInstructions = document.getElementById("ai-custom-instructions") as HTMLTextAreaElement;
const autoContextOverride = document.getElementById("auto-context-override") as HTMLSelectElement;
const appRuleProcess = document.getElementById("app-rule-process") as HTMLInputElement;
const appPickerPanel = document.getElementById("app-picker-panel") as HTMLDivElement;
const appRuleTitle = document.getElementById("app-rule-title") as HTMLInputElement;
const appRuleCategory = document.getElementById("app-rule-category") as HTMLSelectElement;
const appRuleAddBtn = document.getElementById("app-rule-add-btn")!;
const appRulesList = document.getElementById("app-rules-list")!;
const presetEmail = document.getElementById("preset-email")!;
const presetChat = document.getElementById("preset-chat")!;
const presetNotes = document.getElementById("preset-notes")!;
const presetBrief = document.getElementById("preset-brief")!;
const presetReset = document.getElementById("preset-reset")!;
const aiFormatNatural = document.getElementById("ai-format-natural")!;
const aiFormatStructured = document.getElementById("ai-format-structured")!;
const hotkeyDisplay = document.getElementById("hotkey-display") as HTMLElement;
const hotkeyChangeBtn = document.getElementById("hotkey-change-btn") as HTMLButtonElement;
const hotkeyResetBtn = document.getElementById("hotkey-reset-btn") as HTMLButtonElement;
// Transient status line only. The persistent instructions live in #hotkey-hint,
// which is static markup and never touched here, so they are always visible.
const hotkeyStatus = document.getElementById("hotkey-status") as HTMLElement;
const hotkey2Display = document.getElementById("hotkey2-display") as HTMLElement;
const hotkey2ChangeBtn = document.getElementById("hotkey2-change-btn") as HTMLButtonElement;
const hotkey2ClearBtn = document.getElementById("hotkey2-clear-btn") as HTMLButtonElement;
const hotkey2Status = document.getElementById("hotkey2-status") as HTMLElement;
const secondaryProfileCleanup = document.getElementById("secondary-profile-cleanup") as HTMLButtonElement;
const secondaryProfilePrompt = document.getElementById("secondary-profile-prompt") as HTMLButtonElement;
const secondaryProfileAuto = document.getElementById("secondary-profile-auto") as HTMLButtonElement;
const statCount = document.getElementById("stat-count")!;
const statWords = document.getElementById("stat-words")!;
const statWpm = document.getElementById("stat-wpm")!;
const transcriptionFeed = document.getElementById("transcription-feed")!;
const shortcutModePicker = initShortcutModePicker({
  get: () => currentSettings?.recordingMode || "toggle",
  set: (mode) => { currentSettings.recordingMode = mode; void saveSettings(); },
  hotkey: () => currentSettings?.hotkey || "CmdOrCtrl+Shift+Space",
});

const soundsPicker = initSoundsPicker({
  get: () => ({ theme: currentSettings?.soundTheme || "classic", volume: currentSettings?.soundVolume ?? 50 }),
  set: (theme, volume) => { currentSettings.soundTheme = theme; currentSettings.soundVolume = volume; void saveSettings(); },
});
const historySearch = document.getElementById("history-search") as HTMLInputElement;
let historyQuery = "";
let historySearchTimer = 0;
historySearch.addEventListener("input", () => {
  historyQuery = historySearch.value;
  visibleHistoryCount = 50; // reset pagination when the query changes
  window.clearTimeout(historySearchTimer);
  if (!historyQuery.trim()) {
    void loadHistory(false);
  } else {
    historySearchTimer = window.setTimeout(() => void loadHistory(false), 90);
  }
});

// The history the user is currently looking at: filtered if a search is
// active, otherwise everything.
function currentHistoryView(): TranscriptionItem[] {
  return filterHistory(cachedHistory?.items ?? []);
}
/** The one filter behind the list, its count and export: search + audio-only. */
function filterHistory(items: TranscriptionItem[]): TranscriptionItem[] {
  const terms = searchTerms(historyQuery.trim());
  return items.filter((it) => (terms.length === 0 || matchesSearch(it.text, terms)) && (!historyAudioOnly || audioIds.has(it.id)));
}

function buildHistoryJson(items: TranscriptionItem[]): string {
  return JSON.stringify(items, null, 2);
}

function buildHistoryMarkdown(items: TranscriptionItem[]): string {
  let out = "# Onyx History Export\n";
  let lastGroup = "";
  items.forEach(item => {
    const date = new Date(item.timestamp * 1000);
    const groupKey = date.toLocaleDateString(undefined, { weekday: "long", month: "short", day: "numeric", year: "numeric" });
    if (groupKey !== lastGroup) {
      out += `\n## ${groupKey}\n\n`;
      lastGroup = groupKey;
    }
    const timeStr = date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    out += `**${timeStr}** — ${item.text}\n\n`;
  });
  return out;
}

// Simple auto-dismissing toast (reuses the .undo-toast style, no button).
function showToast(message: string, ms = 3000) {
  const toast = document.createElement("div");
  toast.className = "undo-toast";
  toast.textContent = message;
  document.body.appendChild(toast);
  setTimeout(() => toast.remove(), ms);
}

async function exportHistory(format: "json" | "markdown") {
  const items = currentHistoryView();
  if (items.length === 0) {
    showToast("Nothing to export");
    return;
  }
  const ext = format === "json" ? "json" : "md";
  const today = new Date().toISOString().slice(0, 10);
  const path = await save({
    defaultPath: `onyx-history-${today}.${ext}`,
    filters: [{ name: format === "json" ? "JSON" : "Markdown", extensions: [ext] }],
  });
  if (!path) return; // user cancelled
  const contents = format === "json" ? buildHistoryJson(items) : buildHistoryMarkdown(items);
  try {
    await invoke("write_text_file", { path, contents });
    showToast(`Exported ${items.length} transcription${items.length === 1 ? "" : "s"}`);
  } catch (err) {
    console.error(err);
    showToast(`Export failed: ${String(err)}`);
  }
}

// Export: one button opening a two-item menu (JSON, Markdown).
const exportButton = document.getElementById("export-btn") as HTMLButtonElement;
const exportPanel = document.getElementById("export-panel") as HTMLElement;
const exportOptions = [...exportPanel.querySelectorAll<HTMLButtonElement>(".export-option")];
function setExportMenu(open: boolean, focusFirst = false) {
  exportPanel.hidden = !open;
  exportButton.setAttribute("aria-expanded", String(open));
  if (open && focusFirst) exportOptions[0]?.focus();
}
exportButton.addEventListener("click", (e) => {
  e.stopPropagation();
  setExportMenu(exportPanel.hidden, e.detail === 0); // keyboard opens focus the first item
});
exportButton.addEventListener("keydown", (e) => {
  if (e.key === "ArrowDown") { e.preventDefault(); setExportMenu(true, true); }
});
exportPanel.addEventListener("keydown", (e) => {
  const at = exportOptions.indexOf(document.activeElement as HTMLButtonElement);
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    exportOptions[(at + (e.key === "ArrowDown" ? 1 : exportOptions.length - 1)) % exportOptions.length].focus();
  } else if (e.key === "Escape" || e.key === "Tab") {
    if (e.key === "Escape") { e.preventDefault(); exportButton.focus(); }
    setExportMenu(false);
  }
});
document.addEventListener("mousedown", (e) => {
  if (!exportPanel.hidden && !(e.target as Element).closest?.(".export-menu")) setExportMenu(false);
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !exportPanel.hidden) { setExportMenu(false); exportButton.focus(); }
});
document.getElementById("export-json-btn")!.addEventListener("click", () => { setExportMenu(false); void exportHistory("json"); });
document.getElementById("export-md-btn")!.addEventListener("click", () => { setExportMenu(false); void exportHistory("markdown"); });

// Section navigation
const navItems = document.querySelectorAll(".nav-item");
const sections = document.querySelectorAll(".content-section");

navItems.forEach((item) => {
  item.addEventListener("click", () => {
    const target = item.getAttribute("data-section") || "home";
    // If a hotkey capture is in progress, cancel it so the suspended global
    // shortcuts get re-armed instead of being left dead when we navigate away.
    if (primaryCapture.isCapturing()) primaryCapture.cancel();
    if (secondaryCapture.isCapturing()) secondaryCapture.cancel();
    if (writeCapture.isCapturing()) writeCapture.cancel();
    const next = document.getElementById(`section-${target}`);
    if (next?.classList.contains("active")) return;
    // Clear any lingering transient status so the tab reads fresh on entry
    // (the persistent instructions in #hotkey-hint always remain visible).
    primaryCapture.clearStatus();
    secondaryCapture.clearStatus();
    writeCapture.clearStatus();
    resetAiCatalogStatus();
    showPage(target);
  });
});

const SETTINGS_PANELS = ["general", "commands", "appearance"];
const RAPID_SWITCH_MS = 260;
let lastPageSwitchAt = -Infinity;
let lastPanelSwitchAt = -Infinity;
let lastCompanionRequestAt = -Infinity;

document.getElementById("content")?.addEventListener("animationend", (e) => {
  const target = e.target as HTMLElement | null;
  if (target?.classList.contains("page-enter")) target.classList.remove("page-enter");
});

/** Show an app page (or a Settings panel by name). */
function showPage(target: string) {
  if (SETTINGS_PANELS.includes(target)) { showPage("settings"); showSettingsPanel(target); return; }
  const next = document.getElementById(`section-${target}`);
  if (!next || next.classList.contains("active")) return;
  const now = performance.now();
  const rapid = now - lastPageSwitchAt < RAPID_SWITCH_MS;
  lastPageSwitchAt = now;
  navItems.forEach((n) => n.classList.toggle("active", n.getAttribute("data-section") === target));
  // Measure and move the sidebar marker before toggling page visibility so it
  // reads the already-clean sidebar layout without forcing synchronous layout
  // of the newly shown content section.
  moveNavMarker();
  sections.forEach((s) => { if (s !== next) s.classList.remove("active", "page-enter"); });
  next.classList.add("active");
  if (!rapid) next.classList.add("page-enter");
  window.dispatchEvent(new CustomEvent("onyx:page", { detail: target }));
  if (target === "settings") syncSettingsMarker();
  // Preload the other local engine only when a switch is likely (throttled
  // so rapid tab clicks don't spawn redundant background preload threads).
  if (target === "engine") {
    void refreshLocalPreparation();
    if (now - lastCompanionRequestAt > 5000) {
      lastCompanionRequestAt = now;
      void invoke("engine_page_opened").catch(() => {});
    }
  }
  if (target === "ai" && currentSettings?.aiProvider === "local") void refreshLocalModel();
  if (target === "ai" || target === "recording") void refreshAiModels();
}
function showSettingsPanel(panel: string) {
  const nextPanel = document.getElementById(`section-${panel}`);
  if (!nextPanel || nextPanel.classList.contains("active")) return;
  const now = performance.now();
  const rapid = now - lastPanelSwitchAt < RAPID_SWITCH_MS;
  lastPanelSwitchAt = now;
  document.querySelectorAll<HTMLElement>(".settings-tab").forEach((tab) => {
    const on = tab.dataset.panel === panel;
    tab.classList.toggle("active", on);
    tab.setAttribute("aria-selected", String(on));
    tab.tabIndex = on ? 0 : -1;
  });
  document.querySelectorAll<HTMLElement>(".settings-panel").forEach((p) => {
    if (p === nextPanel) {
      p.classList.add("active");
      if (!rapid) p.classList.add("page-enter");
    } else {
      p.classList.remove("active", "page-enter");
    }
  });
  syncSettingsMarker();
}
document.querySelectorAll<HTMLElement>(".settings-tab").forEach((tab, index, all) => {
  tab.addEventListener("click", () => showSettingsPanel(tab.dataset.panel || "general"));
  tab.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    e.preventDefault();
    const next = all[(index + (e.key === "ArrowRight" ? 1 : all.length - 1)) % all.length];
    next.focus(); next.click();
  });
});
document.getElementById("home-view-all")?.addEventListener("click", () => showPage("history"));
window.addEventListener("onyx:show-page", (e) => showPage((e as CustomEvent<string>).detail));

// Window drag & controls — titlebar and sidebar empty space
const titlebar = document.getElementById("titlebar")!;
const sidebar = document.getElementById("sidebar")!;
const appWindow = getCurrentWindow();

titlebar.addEventListener("mousedown", (e) => {
  if ((e.target as HTMLElement).closest("button, select, input, a, .nav-item, .titlebar-button")) return;
  appWindow.startDragging();
});

sidebar.addEventListener("mousedown", (e) => {
  if ((e.target as HTMLElement).closest("button, select, input, a, .nav-item")) return;
  appWindow.startDragging();
});

// Sidebar collapse. Pure window chrome, so it lives in localStorage rather than
// the backend Settings — nothing here needs to survive a reinstall.
const collapseBtn = document.getElementById("collapse-btn")!;
const COLLAPSE_KEY = "sidebarCollapsed";

function applyCollapsed(collapsed: boolean) {
  sidebar.classList.toggle("collapsed", collapsed);
  const label = collapsed ? "Expand sidebar" : "Collapse sidebar";
  collapseBtn.setAttribute("title", label);
  collapseBtn.setAttribute("aria-label", label);
  collapseBtn.setAttribute("aria-expanded", String(!collapsed));
  moveNavMarker();
  requestAnimationFrame(() => moveNavMarker());
}

collapseBtn.addEventListener("click", () => {
  const collapsed = !sidebar.classList.contains("collapsed");
  localStorage.setItem(COLLAPSE_KEY, String(collapsed));
  applyCollapsed(collapsed);
});

// Restore without animating: otherwise a collapsed sidebar visibly slides shut
// on every launch.
sidebar.classList.add("no-anim");
applyCollapsed(localStorage.getItem(COLLAPSE_KEY) === "true");
requestAnimationFrame(() => sidebar.classList.remove("no-anim"));

// Custom window controls handlers
const minimizeBtn = document.getElementById("titlebar-minimize")!;
const maximizeBtn = document.getElementById("titlebar-maximize")!;
const closeBtn = document.getElementById("titlebar-close")!;
const maximizeIcon = document.getElementById("maximize-icon")!;
const restoreIcon = document.getElementById("restore-icon")!;

minimizeBtn.addEventListener("click", () => {
  appWindow.minimize().catch((err) => console.error("[Onyx] minimize failed:", err));
});

maximizeBtn.addEventListener("click", () => {
  // Routed through Rust: tao's cached visibility flag is resynced before the toggle,
  // otherwise toggling maximize on a stale flag hides the window entirely (bug #12).
  invoke("toggle_app_maximize").catch((err) => console.error("[Onyx] maximize failed:", err));
});

let closeInFlight = false;
closeBtn.addEventListener("click", () => {
  // Debounce: a no-op close used to queue a burst of requests (and spam the log).
  if (closeInFlight) return;
  closeInFlight = true;
  invoke("request_app_close")
    .catch((err) => console.error("[Onyx] close failed:", err))
    .finally(() => setTimeout(() => (closeInFlight = false), 500));
});

let maximizeStateEpoch = 0;
async function updateMaximizeIcon() {
  const epoch = ++maximizeStateEpoch;
  const isMax = await appWindow.isMaximized();
  if (epoch !== maximizeStateEpoch) return;
  document.documentElement.dataset.windowState = isMax ? "maximized" : "restored";
  if (isMax) {
    maximizeIcon.classList.add("hidden");
    restoreIcon.classList.remove("hidden");
  } else {
    maximizeIcon.classList.remove("hidden");
    restoreIcon.classList.add("hidden");
  }
}

// Check initial window state
updateMaximizeIcon();

// Listen for resize to update state
appWindow.onResized(() => {
  updateMaximizeIcon();
});

let currentSettings: Settings;

async function loadSettings() {
  currentSettings = await invoke<Settings>("get_settings");
  // Establish native/document appearance and synchronous UI controls first so
  // every tab is ready immediately while non-Home IPC fetches run in parallel.
  setTheme(currentSettings.theme || THEME_DEFAULT);
  syncLearningSettings();

  // Engine
  setEngine(currentSettings.engine);

  // Only current model families are selectable. Migrate obsolete saved choices.
  // Only rescue a truly unknown/blank value so the dropdown never shows empty.
  modelSelect.value = currentSettings.whisperModel;
  let migratedWhisperModel = false;
  if (modelSelect.selectedIndex === -1) {
    modelSelect.value = "turbo-q8";
    currentSettings.whisperModel = modelSelect.value;
    migratedWhisperModel = true;
  }
  syncCustomSelectDisplay(modelSelect);

  // Groq key — mirrored into both the Engine and AI tab inputs.
  syncGroqKeyInputs(currentSettings.groqApiKey);

  // Cloud / Parakeet / Cohere models
  setCloudModel(currentSettings.cloudModel || "accurate");
  setParakeetModel(currentSettings.parakeetModel || "unified-en");
  setCohereModel(currentSettings.cohereModel);
  setLocalCleanup(currentSettings.localCleanup !== false);

  // Recording mode
  setRecordingMode(currentSettings.recordingMode);

  // Hotkey
  renderKeycaps(hotkeyDisplay, currentSettings.hotkey);
  renderSecondaryHotkey();
  renderPasteHotkey();
  soundsPicker.refresh();
  renderSecondaryProfile();

  // Startup & background
  setBackgroundMode(currentSettings.backgroundMode);
  setAutostart(currentSettings.autostart);

  // AI post-processing
  currentSettings.writeModel ||= currentSettings.aiModel || AI_MODEL_DEFAULT;
  setAiEnabled(currentSettings.aiEnabled);
  setAiProvider(currentSettings.aiProvider || "groq");
  syncGeminiControls();
  setAiEditing(currentSettings.aiEditing || "clean");
  setMediaMode(currentSettings.mediaWhileDictating || "pause");
  setAcrylic(currentSettings.acrylic !== false);
  setKeepRecordings(currentSettings.keepRecordings !== false);
  setSkipPauses(currentSettings.skipLongPauses !== false);
  setWriteProvider(currentSettings.writeProvider || "groq");
  renderPromptModel();
  setAiModel(currentSettings.aiModel || AI_MODEL_DEFAULT);
  renderWriteMode();
  setAiProfile(currentSettings.aiProfile || "cleanup");
  setAiPromptFormat(currentSettings.aiPromptFormat || "natural");
  setAiTone(currentSettings.aiTone || "default");
  setAiFormat(currentSettings.aiFormat || "default");
  aiCustomInstructions.value = currentSettings.aiCustomInstructions || "";

  // Auto context override
  autoContextOverride.value = currentSettings.autoContextOverride || "auto";
  syncCustomSelectDisplay(autoContextOverride);
  syncCustomSelectDisplay(appRuleCategory);

  // Kick off non-Home fetches in parallel so WASAPI mic enumeration, dictionary,
  // model checks, and app rules never block the initial Home paint & window reveal.
  if (migratedWhisperModel) void invoke("save_settings", { settings: currentSettings }).catch(() => {});
  void Promise.allSettled([
    loadDictionary(),
    populateMics(),
    checkModelStatus(),
    refreshParakeetDownloadState(),
    refreshCohereDownloadState(),
    refreshLocalCleanupState(),
    loadAppRules(),
    refreshAiModels(),
    refreshLocalPreparation(),
  ]);

  // Only Home's history needs to finish before revealing the window.
  try {
    await loadHistory();
  } catch (error) {
    console.error("Initial history load failed", error);
    statCount.textContent = statWords.textContent = statWpm.textContent = "—";
    transcriptionFeed.textContent = "Couldn't load your history. Reopen Onyx to try again.";
    resolveInitialHistoryFrame();
  }
}

let micsPopulated = false;
async function populateMics() {
  const mics = await invoke<MicDevice[]>("list_microphones");
  const previous = currentSettings.microphone;
  micSelect.innerHTML = "";
  mics.forEach((mic) => {
    const option = document.createElement("option");
    option.value = mic.name;
    option.textContent = mic.name + (mic.is_default ? " (default)" : "");
    micSelect.appendChild(option);
  });
  micSelect.value = previous;
  micsPopulated = true;
  syncCustomSelectDisplay(micSelect);
}

// Mirrors the dispatch arms in recorder.rs. An unrecognized value falls back to local so a
// stale config can never leave the engine unset.
function setEngine(engine: string) {
  const e =
    engine === "cloud"
      ? "cloud"
      : engine === "parakeet"
      ? "parakeet"
      : engine === "cohere"
      ? "cohere"
      : "local";
  currentSettings.engine = e;
  engineLocal.classList.toggle("active", e === "local");
  engineParakeet.classList.toggle("active", e === "parakeet");
  engineCohere.classList.toggle("active", e === "cohere");
  engineCloud.classList.toggle("active", e === "cloud");
  localSettings.classList.toggle("hidden", e !== "local");
  parakeetSettings.classList.toggle("hidden", e !== "parakeet");
  cohereSettings.classList.toggle("hidden", e !== "cohere");
  cloudSettings.classList.toggle("hidden", e !== "cloud");
  cloudModelSettings.classList.toggle("hidden", e !== "cloud");
  // A progress bar shows only on its own engine's tab, and only while that engine is
  // actually downloading — so switching tabs mid-download never strands a bar in the
  // wrong place, and returning to the tab shows it again at its real progress.
  downloadProgress.classList.toggle("hidden", !(e === "local" && whisperDownloading));
  parakeetDownloadProgress.classList.toggle("hidden", !(e === "parakeet" && parakeetDownloading));
  cohereDownloadProgress.classList.toggle("hidden", !(e === "cohere" && cohereDownloading));
  updateEngineSetupNote();
}

function setParakeetModel(variant: string) {
  const v = ["unified-en", "v3-gguf"].includes(variant) ? variant : "unified-en";
  currentSettings.parakeetModel = v;
  parakeetModelSelect.value = v;
  syncCustomSelectDisplay(parakeetModelSelect);
}

/// Reflect whether the selected variant is on disk, so the button says what it will do.
async function refreshParakeetDownloadState() {
  try {
    const present = await invoke<boolean>("check_parakeet_downloaded", {
      variant: currentSettings.parakeetModel || "unified-en",
    });
    parakeetDownloadBtn.textContent = present ? "Re-download" : "Download";
    parakeetDeleteBtn.classList.toggle("hidden", !present);
    parakeetModelPresent = present;
  } catch {
    parakeetDownloadBtn.textContent = "Download";
    parakeetDeleteBtn.classList.add("hidden");
  }
  updateEngineSetupNote();
}

const COHERE_VARIANTS = ["2.0", "2.0-nano"];
const COHERE_SIZES: Record<string, string> = { "2.0": "about 2.35 GB", "2.0-nano": "about 528 MB" };

function normalizeCohereVariant(variant: string | undefined): string {
  // The removed Cohere 1 value ("03_2026") and anything unknown map to 2.0, as on the backend.
  return COHERE_VARIANTS.includes(variant || "") ? (variant as string) : "2.0";
}

function setCohereModel(variant: string) {
  const v = normalizeCohereVariant(variant);
  currentSettings.cohereModel = v;
  cohereModelSelect.value = v;
  syncCustomSelectDisplay(cohereModelSelect);
}

async function refreshCohereDownloadState() {
  try {
    const present = await invoke<boolean>("check_cohere_downloaded", {
      variant: normalizeCohereVariant(currentSettings.cohereModel),
    });
    cohereDownloadBtn.textContent = present ? "Re-download" : "Download";
    cohereDeleteBtn.classList.toggle("hidden", !present);
    cohereModelPresent = present;
  } catch {
    cohereDownloadBtn.textContent = "Download";
    cohereDeleteBtn.classList.add("hidden");
  }
  updateEngineSetupNote();
}

/// First-run guidance: name the one thing still missing for the selected engine. A new user
/// otherwise sees an ordinary settings page with nothing to indicate that local transcription
/// needs a model downloaded before the hotkey will produce anything at all.
function updateEngineSetupNote() {
  let msg = "";
  if (currentSettings.engine === "local" && !whisperModelPresent) {
    msg =
      "No Whisper model downloaded yet — dictation won't work until you download one. Pick a size above and click Download.";
  } else if (currentSettings.engine === "parakeet" && !parakeetModelPresent) {
    msg =
      "No Parakeet model downloaded yet — dictation won't work until you download one. Click Download above (about 740 MB).";
  } else if (currentSettings.engine === "cohere" && !cohereModelPresent) {
    msg =
      `No Cohere model downloaded yet — dictation won't work until you download one. Click Download above (${COHERE_SIZES[normalizeCohereVariant(currentSettings.cohereModel)]}).`;
  } else if (currentSettings.engine === "cloud" && !(currentSettings.groqApiKey || "").trim()) {
    msg =
      "No Groq API key set — cloud transcription won't work until you add one. Get a free key at console.groq.com (Groq, not grok.com).";
  }
  engineSetupNote.textContent = msg;
  engineSetupNote.classList.toggle("hidden", !msg);
}

function setCloudModel(model: string) {
  const m = model === "fast" ? "fast" : "accurate";
  currentSettings.cloudModel = m;
  modelFast.classList.toggle("active", m === "fast");
  modelAccurate.classList.toggle("active", m === "accurate");
}

function setAiEnabled(enabled: boolean) {
  currentSettings.aiEnabled = enabled;
  aiOff.classList.toggle("active", !enabled);
  aiOn.classList.toggle("active", enabled);
  // Every setting below the toggle only takes effect when AI is on. Leaving them
  // visible while off invites the reader to change them and wonder why nothing
  // happens, so hide the lot and say why in their place.
  aiOptions.classList.toggle("hidden", !enabled);
  aiDisabledNote.classList.toggle("hidden", enabled);
  updateAiKeyWarning();
}

/// Keep the Engine-tab and AI-tab key inputs showing one value, and refresh the warning.
function syncGroqKeyInputs(value: string) {
  value = value || "";
  currentSettings.groqApiKey = value;
  if (groqKey.value !== value) groqKey.value = value;
  if (aiGroqKey.value !== value) aiGroqKey.value = value;
  if (writeGroqKey.value !== value) writeGroqKey.value = value;
  updateAiKeyWarning();
  updateEngineSetupNote();
}

/// Say so when AI cleanup is on but has no key. Without this the failure is invisible:
/// the pipeline treats a missing key as a failed AI call, falls back to deterministic
/// cleanup, and records the reason only in the debug log — so the feature looks broken.
function updateAiKeyWarning() {
  // Tolerate a config written by an older build that has no key field at all: a throw here
  // would abort loadSettings and leave the whole window half-populated.
  const missing = currentSettings.aiEnabled && currentSettings.aiProvider === "groq" && !(currentSettings.groqApiKey || "").trim();
  aiKeyMissingNote.classList.toggle("hidden", !missing);
  document.getElementById("write-key-note")?.classList.toggle("hidden", !currentSettings.writeEnabled || currentSettings.writeProvider === "gemini" || !!(currentSettings.groqApiKey || "").trim());
}

// Appearance — the default is System (platform convention: Apple HIG, Material,
// Windows guidance all say follow the OS, never force one side). On stock
// Windows 11 that resolves to light. Explicit light/dark always win, and the
// OS is re-resolved live when Windows switches under a running app.
type Theme = "light" | "dark" | "system";
const THEME_DEFAULT: Theme = "system";

function resolveTheme(t: Theme): "light" | "dark" {
  if (t === "light") return "light";
  if (t === "system") {
    return window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
  }
  return "dark";
}

let themeRequest = 0;
function setTheme(theme: string) {
  const t: Theme = theme === "light" || theme === "system" ? theme : "dark";
  currentSettings.theme = t;
  // Cache for the pre-paint head script so the next launch paints correctly
  // before settings load. Storage failures must never break a theme change.
  try {
    localStorage.setItem("typr-theme", t);
  } catch {}
  const resolved = resolveTheme(t);
  // Repaint the page together with the native window theme, not ahead of it:
  // flipping the page first showed it over the old backdrop for a moment
  // ("flashes, then switches"). Never wait more than ~120 ms, and only the
  // latest request may paint, so quick toggles always end on the last choice.
  const request = ++themeRequest;
  let painted = false;
  const paint = () => {
    if (painted || request !== themeRequest) return;
    painted = true;
    requestAnimationFrame(() => { if (request === themeRequest) document.documentElement.dataset.theme = resolved; });
  };
  const material = syncMaterial(t, resolved === "light", currentSettings.acrylic !== false);
  if (document.documentElement.dataset.theme === resolved) paint();
  else {
    void material.finally(paint);
    window.setTimeout(paint, 120);
  }
  themeLight.classList.toggle("active", t === "light");
  themeDark.classList.toggle("active", t === "dark");
  themeSystem.classList.toggle("active", t === "system");
  // The recording overlay is a separate window with its own document, so it
  // cannot see this attribute — push the choice to it instead. A failure here
  // must never break a settings change, hence the swallowed rejection.
  emit("theme-changed", { theme: t, resolved }).catch(() => {});
}

// Follow the OS while "system" is selected. Registered once — the guard keeps
// an OS switch from touching an explicit light/dark choice.
window.matchMedia("(prefers-color-scheme: light)").addEventListener("change", (e) => {
  if ((currentSettings?.theme || THEME_DEFAULT) === "system") {
    document.documentElement.dataset.theme = e.matches ? "light" : "dark";
    void syncMaterial("system", e.matches, currentSettings?.acrylic !== false);
    emit("theme-changed", { theme: "system", resolved: e.matches ? "light" : "dark" }).catch(() => {});
  }
});

function setBackgroundMode(enabled: boolean) {
  currentSettings.backgroundMode = enabled;
  bgOff.classList.toggle("active", !enabled);
  bgOn.classList.toggle("active", enabled);
}

function setAutostart(enabled: boolean) {
  currentSettings.autostart = enabled;
  autostartOff.classList.toggle("active", !enabled);
  autostartOn.classList.toggle("active", enabled);
  // Auto-start implies background — reflect the forced state in the UI.
  if (enabled) setBackgroundMode(true);
}

let aiCatalog: AiModelCatalog | null = null;
let aiCatalogNotice = "";
let aiCatalogKey = "";
let aiCatalogCheckedAt = 0;
let aiCatalogGeneration = 0;
let aiCatalogPending: { key: string; promise: Promise<void> } | null = null;
let aiCatalogStatusEpoch = 0;
let aiCatalogStatusTimer: number | undefined;
let aiCatalogCooldownUntil = 0;

function clearAiCatalogStatusTimer(): void {
  if (aiCatalogStatusTimer !== undefined) window.clearInterval(aiCatalogStatusTimer);
  aiCatalogStatusTimer = undefined;
}

function resetAiCatalogStatus(): void {
  ++aiCatalogStatusEpoch;
  aiCatalogNotice = "";
  clearAiCatalogStatusTimer();
  document.querySelectorAll<HTMLElement>(".ai-model-status").forEach(el => {
    if (el.textContent) el.textContent = "";
  });
}

function setAiCatalogStatus(message: string, epoch = aiCatalogStatusEpoch): void {
  if (epoch !== aiCatalogStatusEpoch) return;
  clearAiCatalogStatusTimer();
  const elements = document.querySelectorAll<HTMLElement>(".ai-model-status");
  const paint = (text: string) => elements.forEach(el => {
    if (el.textContent !== text) el.textContent = text;
  });
  if (/^Try Refresh again in \d+ seconds\.$/.test(message)) {
    const tick = () => {
      const seconds = Math.max(0, Math.ceil((aiCatalogCooldownUntil - Date.now()) / 1000));
      if (seconds === 0) {
        clearAiCatalogStatusTimer();
        if (aiCatalog?.warning === message) aiCatalog.warning = null;
        paint("");
      } else {
        paint(`Try again in ${seconds} second${seconds === 1 ? "" : "s"}.`);
      }
    };
    if (aiCatalogCooldownUntil > Date.now()) aiCatalogStatusTimer = window.setInterval(tick, 250);
    tick();
  } else {
    paint(message);
  }
}

function renderAiModelChoices(): void {
  const ids = (aiCatalog?.models.map(model => model.id) ?? STARTER_AI_MODELS).filter(validAiModelId);
  // Preserve saved IDs during offline, failed and in-progress discovery.
  for (const selected of [currentSettings.aiModel, currentSettings.writeModel, currentSettings.promptAiModel]) {
    if (selected && !ids.includes(selected)) ids.unshift(selected);
  }
  for (const id of ["ai-model-select", "write-model-select", "prompt-model-select"]) {
    const selected = (id === "write-model-select" ? currentSettings.writeModel
      : id === "prompt-model-select" ? currentSettings.promptAiModel : currentSettings.aiModel) || currentSettings.aiModel || AI_MODEL_DEFAULT;
    const select = document.getElementById(id) as HTMLSelectElement;
    select.replaceChildren(...ids.map(model => {
      const option = document.createElement("option");
      option.value = model; option.textContent = model;
      return option;
    }));
    select.value = selected;
    syncCustomSelectDisplay(select);
  }
}

function renderAiCatalogStatus(epoch = aiCatalogStatusEpoch): void {
  const count = aiCatalog?.models.length ?? 0;
  setAiCatalogStatus(aiCatalogNotice || aiCatalog?.warning || (aiCatalog?.source === "live"
    ? `${count} text models available. The list updates automatically.`
    : currentSettings.groqApiKey.trim() ? "Showing saved models. Refresh to check availability."
    : "Add your Groq API key to discover available models."), epoch);
}

async function refreshAiModels(forceRefresh = false): Promise<void> {
  if (!currentSettings) return;
  if (!forceRefresh && !currentSettings.aiEnabled && currentSettings.engine !== "cloud") return;
  const key = currentSettings.groqApiKey.trim();
  if (aiCatalogPending?.key === key) return aiCatalogPending.promise;
  const interval = aiCatalog?.source === "live" && !aiCatalog.warning ? 3_600_000 : 60_000;
  if (!forceRefresh && aiCatalogKey === key && Date.now() - aiCatalogCheckedAt < interval) return;
  const generation = ++aiCatalogGeneration;
  const statusEpoch = aiCatalogStatusEpoch;
  const buttons = document.querySelectorAll<HTMLButtonElement>("#ai-model-refresh, #write-model-refresh");
  buttons.forEach(button => { button.disabled = true; button.textContent = "Refreshing…"; });
  setAiCatalogStatus(key ? "Checking Groq models…" : "Loading saved models…", statusEpoch);
  const promise = (async () => {
    try {
      const catalog = await invoke<AiModelCatalog>("list_ai_models", { forceRefresh, expectedKey: key });
      // An old account's response must never change the new key's UI.
      if (generation !== aiCatalogGeneration || currentSettings.groqApiKey.trim() !== key) return;
      aiCatalog = catalog; aiCatalogKey = key; aiCatalogCheckedAt = Date.now(); aiCatalogNotice = "";
      const cooldown = /^Try Refresh again in (\d+) seconds\.$/.exec(catalog.warning ?? "");
      aiCatalogCooldownUntil = cooldown ? Date.now() + Number(cooldown[1]) * 1000 : 0;
      const ids = catalog.models.map(model => model.id).filter(validAiModelId);
      if (catalog.source === "live" && !catalog.warning && ids.length) {
        const previous = { aiModel: currentSettings.aiModel, writeModel: currentSettings.writeModel };
        const notices: string[] = [];
        for (const field of ["aiModel", "writeModel"] as const) {
          const selected = currentSettings[field];
          if (!ids.includes(selected)) {
            const replacement = replacementAiModel(selected, ids);
            if (replacement) {
              currentSettings[field] = replacement;
              notices.push(`${field === "aiModel" ? "Cleanup" : "Write Mode"}: ${selected} is no longer listed. Switched to ${replacement}.`);
            }
          }
        }
        if (notices.length) {
          aiCatalogNotice = notices.join(" ");
          try { await saveSettings(); }
          catch {
            Object.assign(currentSettings, previous);
            aiCatalogNotice = "Could not save updated model choices. Your previous choices were kept; try Refresh again.";
          }
        }
      }
      if (generation !== aiCatalogGeneration || currentSettings.groqApiKey.trim() !== key) return;
      renderAiModelChoices(); renderAiCatalogStatus(statusEpoch);
    } catch {
      if (generation !== aiCatalogGeneration || currentSettings.groqApiKey.trim() !== key) return;
      aiCatalogKey = key; aiCatalogCheckedAt = Date.now();
      setAiCatalogStatus("Could not load Groq models. Your selection was kept; try Refresh again.", statusEpoch);
    } finally {
      if (generation === aiCatalogGeneration) {
        aiCatalogPending = null;
        buttons.forEach(button => { button.disabled = false; button.textContent = "Refresh"; });
      }
    }
  })();
  aiCatalogPending = { key, promise };
  return promise;
}

document.querySelectorAll<HTMLButtonElement>("#ai-model-refresh, #write-model-refresh").forEach(button => {
  button.addEventListener("click", () => void refreshAiModels(true));
});
window.addEventListener("focus", () => void refreshAiModels());
setInterval(() => { if (pageOnScreen()) void refreshAiModels(); }, 3_600_000);

function setAiModel(model: string, statusEpoch = aiCatalogStatusEpoch) {
  const m = validAiModelId(model.trim()) ? model.trim() : AI_MODEL_DEFAULT;
  currentSettings.aiModel = m;
  renderAiModelChoices();
  aiCatalogNotice = "";
  renderAiCatalogStatus(statusEpoch);
}

function setAiProfile(profile: string) {
  const p = profile === "prompt" ? "prompt" : profile === "auto" ? "auto" : "cleanup";
  currentSettings.aiProfile = p;
  aiProfileCleanup.classList.toggle("active", p === "cleanup");
  aiProfilePrompt.classList.toggle("active", p === "prompt");
  aiProfileAuto.classList.toggle("active", p === "auto");
  // Both sub-selectors qualify the profile above them, so each is shown only for
  // the profile it belongs to. The context picker was previously never toggled at
  // all and sat visible under Cleanup and Prompt Mode, where it does nothing.
  aiFormatSettings.classList.toggle("hidden", p !== "prompt");
  autoContextRow.classList.toggle("hidden", p !== "auto");
}

function setAiPromptFormat(format: string) {
  const f = format === "structured" ? "structured" : "natural";
  currentSettings.aiPromptFormat = f;
  aiFormatNatural.classList.toggle("active", f === "natural");
  aiFormatStructured.classList.toggle("active", f === "structured");
}

function setAiTone(tone: string) {
  const t = ["formal", "casual", "concise"].includes(tone) ? tone : "default";
  currentSettings.aiTone = t;
  aiToneDefault.classList.toggle("active", t === "default");
  aiToneFormal.classList.toggle("active", t === "formal");
  aiToneCasual.classList.toggle("active", t === "casual");
  aiToneConcise.classList.toggle("active", t === "concise");
}

function setAiFormat(format: string) {
  const f = ["bullets", "paragraphs", "raw"].includes(format) ? format : "default";
  currentSettings.aiFormat = f;
  aiStyleDefault.classList.toggle("active", f === "default");
  aiStyleBullets.classList.toggle("active", f === "bullets");
  aiStyleParagraphs.classList.toggle("active", f === "paragraphs");
  aiStyleRaw.classList.toggle("active", f === "raw");
}

// One-click presets set the Tone + Formatting toggles together (no separate backend).
function applyPreset(tone: string, format: string) {
  setAiTone(tone);
  setAiFormat(format);
  saveSettings();
}

function setRecordingMode(mode: string) {
  currentSettings.recordingMode = mode;
  shortcutModePicker.refresh();
}

async function checkModelStatus() {
  const downloaded = await invoke<boolean>("check_model_downloaded", {
    modelSize: modelSelect.value,
  });
  // Standardized with Parakeet: a present model offers "Re-download" (still clickable) rather
  // than a disabled checkmark, so a corrupted or interrupted file can be re-fetched from the UI.
  downloadBtn.textContent = downloaded ? "Re-download" : "Download";
  deleteModelBtn.classList.toggle("hidden", !downloaded);
  (downloadBtn as HTMLButtonElement).disabled = false;
  whisperModelPresent = downloaded;
  updateEngineSetupNote();
}

async function saveSettings() {
  if (micsPopulated && micSelect.options.length > 0) {
    currentSettings.microphone = micSelect.value;
  }
  currentSettings.whisperModel = modelSelect.value;
  // Both key inputs are mirrored, so either is authoritative; syncing here keeps a save
  // triggered by some other control from writing back a stale value.
  syncGroqKeyInputs(currentSettings.groqApiKey);
  currentSettings.aiCustomInstructions = aiCustomInstructions.value;
  await invoke("save_settings", { settings: currentSettings });
}


// Event listeners
engineLocal.addEventListener("click", () => {
  setEngine("local");
  saveSettings();
});

engineCloud.addEventListener("click", () => {
  setEngine("cloud");
  saveSettings();
});

engineParakeet.addEventListener("click", () => {
  setEngine("parakeet");
  saveSettings();
  refreshParakeetDownloadState();
});

parakeetModelSelect.addEventListener("change", () => {
  setParakeetModel(parakeetModelSelect.value);
  saveSettings();
  refreshParakeetDownloadState();
});

parakeetDownloadBtn.addEventListener("click", async () => {
  const variant = currentSettings.parakeetModel || "unified-en";
  parakeetDownloadBtn.disabled = true;
  parakeetDownloadBtn.textContent = "Downloading…";
  parakeetDownloading = true;
  activeProgressFill = parakeetProgressFill;
  parakeetProgressFill.style.width = "0%";
  parakeetDownloadProgress.classList.remove("hidden");
  try {
    await invoke("download_parakeet_model", { variant });
    showToast("Parakeet model ready");
  } catch (e) {
    showToast(String(e));
  } finally {
    parakeetDownloading = false;
    if (activeProgressFill === parakeetProgressFill) activeProgressFill = null;
    parakeetDownloadProgress.classList.add("hidden");
    parakeetDownloadBtn.disabled = false;
    // refreshParakeetDownloadState sets the label to "Re-download" (present) or "Download".
    refreshParakeetDownloadState();
  }
});

engineCohere.addEventListener("click", () => {
  setEngine("cohere");
  saveSettings();
  refreshCohereDownloadState();
});

cohereModelSelect.addEventListener("change", () => {
  setCohereModel(cohereModelSelect.value);
  saveSettings();
  refreshCohereDownloadState();
});

cohereDownloadBtn.addEventListener("click", async () => {
  const variant = normalizeCohereVariant(currentSettings.cohereModel);
  cohereDownloadBtn.disabled = true;
  cohereDownloadBtn.textContent = "Downloading…";
  cohereDownloading = true;
  activeProgressFill = cohereProgressFill;
  cohereProgressFill.style.width = "0%";
  cohereDownloadProgress.classList.remove("hidden");
  try {
    await invoke("download_cohere_model", { variant });
    showToast("Cohere model ready");
  } catch (e) {
    showToast(String(e));
  } finally {
    cohereDownloading = false;
    if (activeProgressFill === cohereProgressFill) activeProgressFill = null;
    cohereDownloadProgress.classList.add("hidden");
    cohereDownloadBtn.disabled = false;
    refreshCohereDownloadState();
  }
});

micSelect.addEventListener("change", () => saveSettings());

micSelect.addEventListener("mousedown", () => {
  populateMics();
});

modelSelect.addEventListener("change", async () => {
  await checkModelStatus();
  saveSettings();
});

downloadBtn.addEventListener("click", async () => {
  (downloadBtn as HTMLButtonElement).disabled = true;
  downloadBtn.textContent = "Downloading\u2026";
  whisperDownloading = true;
  activeProgressFill = progressFill;
  progressFill.style.width = "0%";
  downloadProgress.classList.remove("hidden");

  try {
    await invoke("download_model", { modelSize: modelSelect.value });
    downloadBtn.textContent = "Re-download";
    deleteModelBtn.classList.remove("hidden");
    // The model is on disk now, so clear the first-run note. Set directly rather than via
    // checkModelStatus() so the "Retry" label on the failure path below is left alone.
    whisperModelPresent = true;
    updateEngineSetupNote();
  } catch (e) {
    downloadBtn.textContent = "Retry";
    console.error("Download failed:", e);
  }
  whisperDownloading = false;
  if (activeProgressFill === progressFill) activeProgressFill = null;
  (downloadBtn as HTMLButtonElement).disabled = false;
  downloadProgress.classList.add("hidden");
});

deleteModelBtn.addEventListener("click", async () => {
  deleteModelBtn.disabled = true;
  const originalLabel = deleteModelBtn.textContent;
  deleteModelBtn.textContent = "Removing?";
  try {
    await invoke("delete_whisper_model", { modelSize: modelSelect.value });
    showToast("Whisper model removed from disk");
  } catch (e) {
    showToast(String(e));
  } finally {
    deleteModelBtn.disabled = false;
    deleteModelBtn.textContent = originalLabel;
    await checkModelStatus();
  }
});

parakeetDeleteBtn.addEventListener("click", async () => {
  const variant = currentSettings.parakeetModel || "unified-en";
  parakeetDeleteBtn.disabled = true;
  const originalLabel = parakeetDeleteBtn.textContent;
  parakeetDeleteBtn.textContent = "Removing?";
  try {
    await invoke("delete_parakeet_model", { variant });
    showToast("Parakeet model removed from disk");
  } catch (e) {
    showToast(String(e));
  } finally {
    parakeetDeleteBtn.disabled = false;
    parakeetDeleteBtn.textContent = originalLabel;
    await refreshParakeetDownloadState();
  }
});

cohereDeleteBtn.addEventListener("click", async () => {
  const variant = normalizeCohereVariant(currentSettings.cohereModel);
  cohereDeleteBtn.disabled = true;
  const originalLabel = cohereDeleteBtn.textContent;
  cohereDeleteBtn.textContent = "Removing…";
  try {
    await invoke("delete_cohere_model", { variant });
    showToast("Cohere model removed from disk");
  } catch (e) {
    showToast(String(e));
  } finally {
    cohereDeleteBtn.disabled = false;
    cohereDeleteBtn.textContent = originalLabel;
    await refreshCohereDownloadState();
  }
});

// Local cleanup ("Clean up what I say"): Hex's on-device tagger.
interface LocalCleanupStatus { enabled: boolean; installed: boolean; installing: boolean; loaded: boolean; downloadBytes: number; }
const localCleanupStatusEl = document.getElementById("local-cleanup-status")!;
const localCleanupDeleteBtn = document.getElementById("local-cleanup-delete-btn") as HTMLButtonElement;
let localCleanupDownloading = false;

function setLocalCleanup(enabled: boolean) {
  currentSettings.localCleanup = enabled;
  document.getElementById("local-cleanup-on")!.classList.toggle("active", enabled);
  document.getElementById("local-cleanup-off")!.classList.toggle("active", !enabled);
}

async function refreshLocalCleanupState() {
  try {
    const status = await invoke<LocalCleanupStatus>("get_local_cleanup_status");
    const mb = Math.round(status.downloadBytes / 1_000_000);
    let text = "";
    if (localCleanupDownloading || status.installing) text = `Downloading the cleanup model (${mb} MB)…`;
    else if (!status.installed) text = currentSettings.localCleanup
      ? `Downloads automatically (${mb} MB).`
      : "";
    localCleanupStatusEl.textContent = text;
    localCleanupStatusEl.classList.toggle("hidden", !text);
    localCleanupDeleteBtn.classList.toggle("hidden", !status.installed || localCleanupDownloading);
  } catch {
    localCleanupStatusEl.textContent = "";
    localCleanupStatusEl.classList.add("hidden");
  }
}

async function downloadLocalCleanup() {
  if (localCleanupDownloading) return;
  localCleanupDownloading = true;
  await refreshLocalCleanupState();
  try {
    await invoke("download_local_cleanup_model");
    showToast("Local cleanup ready");
  } catch (e) {
    showToast(String(e));
  } finally {
    localCleanupDownloading = false;
    await refreshLocalCleanupState();
  }
}

document.getElementById("local-cleanup-on")!.addEventListener("click", async () => {
  setLocalCleanup(true);
  await saveSettings();
  const status = await invoke<LocalCleanupStatus>("get_local_cleanup_status").catch(() => null);
  if (status && !status.installed) await downloadLocalCleanup();
  else await refreshLocalCleanupState();
});
document.getElementById("local-cleanup-off")!.addEventListener("click", async () => {
  setLocalCleanup(false);
  await saveSettings();
  await refreshLocalCleanupState();
});
localCleanupDeleteBtn.addEventListener("click", async () => {
  localCleanupDeleteBtn.disabled = true;
  try {
    await invoke("delete_local_cleanup_model");
    setLocalCleanup(false);
    showToast("Cleanup model removed; local cleanup is off");
  } catch (e) {
    showToast(String(e));
  } finally {
    localCleanupDeleteBtn.disabled = false;
    await refreshLocalCleanupState();
  }
});

// Mirror on every keystroke so the warning clears as soon as a key is pasted, and persist
// on change (blur) as before — one setting, edited from either tab.
groqKey.addEventListener("input", () => syncGroqKeyInputs(groqKey.value));
aiGroqKey.addEventListener("input", () => syncGroqKeyInputs(aiGroqKey.value));
writeGroqKey.addEventListener("input", () => syncGroqKeyInputs(writeGroqKey.value));
async function saveGroqKeyAndRefresh(): Promise<void> {
  try {
    await saveSettings();
    // Invalidate a refresh started before the key was saved, including an
    // account mismatch response that would otherwise hold the retry timer.
    ++aiCatalogGeneration; aiCatalogPending = null; aiCatalogCheckedAt = 0;
    await refreshAiModels();
  }
  catch { setAiCatalogStatus("Could not save your API key. Try entering it again."); }
}
writeGroqKey.addEventListener("change", () => void saveGroqKeyAndRefresh());
groqKey.addEventListener("change", () => void saveGroqKeyAndRefresh());
aiGroqKey.addEventListener("change", () => void saveGroqKeyAndRefresh());

aiOff.addEventListener("click", () => {
  setAiEnabled(false);
  saveSettings();
});

// AI provider: on-device S1-mini, Gemini or Groq.
// Gemini (Google AI Studio): one key, a model per use.
const geminiKeyInput = document.getElementById("ai-gemini-key") as HTMLInputElement;
const geminiSelects: [HTMLSelectElement, "geminiModel" | "promptGeminiModel" | "writeGeminiModel"][] = [
  [document.getElementById("gemini-model-select") as HTMLSelectElement, "geminiModel"],
  [document.getElementById("prompt-gemini-select") as HTMLSelectElement, "promptGeminiModel"],
  [document.getElementById("write-gemini-select") as HTMLSelectElement, "writeGeminiModel"],
];
function syncGeminiControls() {
  if (geminiKeyInput.value !== (currentSettings.geminiApiKey || "")) geminiKeyInput.value = currentSettings.geminiApiKey || "";
  for (const [select, field] of geminiSelects) {
    select.value = currentSettings[field] || "gemini-3.5-flash-lite";
    syncCustomSelectDisplay(select);
  }
}
geminiKeyInput.addEventListener("change", () => { currentSettings.geminiApiKey = geminiKeyInput.value.trim(); updateAiKeyWarning(); saveSettings(); });
for (const [select, field] of geminiSelects) {
  select.addEventListener("change", () => { currentSettings[field] = select.value; saveSettings(); });
}

function setAiProvider(provider: string) {
  const choice = provider === "gemini" || provider === "local" ? provider : "groq";
  currentSettings.aiProvider = choice;
  for (const id of ["local", "gemini", "groq"]) document.getElementById(`ai-provider-${id}`)!.classList.toggle("active", choice === id);
  document.getElementById("ai-local-row")!.classList.toggle("hidden", choice !== "local");
  document.getElementById("ai-gemini-key-row")!.classList.toggle("hidden", choice !== "gemini");
  document.getElementById("ai-gemini-model-row")!.classList.toggle("hidden", choice !== "gemini");
  document.getElementById("ai-groq-row")!.classList.toggle("hidden", choice !== "groq");
  document.getElementById("ai-model-settings")!.classList.toggle("hidden", choice !== "groq");
  updateAiKeyWarning();
  if (choice === "local") void refreshLocalModel();
}

// On-device cleanup model (llama.cpp + S1-mini).
const localModelSelect = document.getElementById("local-model-select") as HTMLSelectElement;
const localModelDownload = document.getElementById("local-model-download") as HTMLButtonElement;
const localModelDelete = document.getElementById("local-model-delete") as HTMLButtonElement;
const localModelStatus = document.getElementById("local-model-status")!;
let localDownloading = false;
async function refreshLocalModel() {
  if (!currentSettings) return;
  const model = currentSettings.localModel || "s1-dev";
  if (localModelSelect.value !== model) { localModelSelect.value = model; syncCustomSelectDisplay(localModelSelect); }
  if (localDownloading) return;
  try {
    const status = await invoke<{ runtime: boolean; model: boolean; running: boolean; label: string; sizeMb: number }>("local_llm_status", { model });
    const installed = status.runtime && status.model;
    localModelDownload.classList.toggle("hidden", installed);
    const dlLabel = `Download (${status.sizeMb} MB)`;
    if (localModelDownload.textContent !== dlLabel) localModelDownload.textContent = dlLabel;
    localModelDelete.classList.toggle("hidden", !status.model);
    localModelStatus.classList.remove("warn");
    const msg = !installed ? `Download once to use ${status.label} on this PC.`
      : status.running ? `${status.label} is ready.` : `${status.label} is installed. It starts in the background.`;
    if (localModelStatus.textContent !== msg) localModelStatus.textContent = msg;
  } catch (error) {
    localModelStatus.textContent = String(error);
  }
}
localModelSelect.addEventListener("change", () => {
  currentSettings.localModel = localModelSelect.value;
  saveSettings();
  void refreshLocalModel();
});
localModelDownload.addEventListener("click", async () => {
  localDownloading = true;
  localModelDownload.disabled = true;
  localModelStatus.textContent = "Downloading…";
  try {
    await invoke("download_local_llm", { model: currentSettings.localModel || "s1-dev" });
    localModelStatus.textContent = "Downloaded. Starting the model…";
  } catch (error) {
    localModelStatus.classList.add("warn");
    localModelStatus.textContent = `Download failed: ${error}`;
  } finally {
    localDownloading = false;
    localModelDownload.disabled = false;
    void refreshLocalModel();
  }
});
localModelDelete.addEventListener("click", async () => {
  await invoke("delete_local_llm", { model: currentSettings.localModel || "s1-dev" }).catch(() => {});
  void refreshLocalModel();
});
listen<{ percent: number }>("download-progress", (event) => {
  if (localDownloading) localModelStatus.textContent = `Downloading… ${Math.floor(event.payload.percent)}%`;
});
window.setInterval(() => {
  if (currentSettings?.aiProvider === "local" && pageOnScreen()
    && document.getElementById("section-ai")?.classList.contains("active")) {
    void refreshLocalModel();
  }
}, 3000);
// Write Mode provider: Gemini or Groq, each with its own model.
function setWriteProvider(provider: string) {
  const gemini = provider === "gemini";
  currentSettings.writeProvider = gemini ? "gemini" : "groq";
  document.getElementById("write-provider-groq")!.classList.toggle("active", !gemini);
  document.getElementById("write-provider-gemini")!.classList.toggle("active", gemini);
  document.getElementById("write-gemini-row")!.classList.toggle("hidden", !gemini);
  document.getElementById("write-groq-key-row")!.classList.toggle("hidden", gemini);
  document.getElementById("write-groq-model-row")!.classList.toggle("hidden", gemini);
  updateAiKeyWarning();
}
document.getElementById("write-provider-groq")!.addEventListener("click", () => { setWriteProvider("groq"); saveSettings(); });
document.getElementById("write-provider-gemini")!.addEventListener("click", () => { setWriteProvider("gemini"); saveSettings(); });

// Skip long pauses before recognition.
function setSkipPauses(enabled: boolean) {
  currentSettings.skipLongPauses = enabled;
  document.getElementById("skip-pauses-on")!.classList.toggle("active", enabled);
  document.getElementById("skip-pauses-off")!.classList.toggle("active", !enabled);
}
document.getElementById("skip-pauses-on")!.addEventListener("click", () => { setSkipPauses(true); saveSettings(); });
document.getElementById("skip-pauses-off")!.addEventListener("click", () => { setSkipPauses(false); saveSettings(); });

// The paste-again shortcut (default Ctrl+Alt+V); empty means off.
const pasteHotkeyDisplay = document.getElementById("paste-hotkey-display")!;
const pasteHotkeyStatus = document.getElementById("paste-hotkey-status")!;
const pasteHotkeyClear = document.getElementById("paste-hotkey-clear") as HTMLButtonElement;
function renderPasteHotkey(): void {
  const v = currentSettings?.pasteLastEnabled === false ? "" : currentSettings?.pasteLastHotkey || "";
  renderKeycaps(document.getElementById("paste-hotkey-display")!, v, "Off");
  (document.getElementById("paste-hotkey-clear") as HTMLButtonElement).disabled = !v;
}

function setAcrylic(enabled: boolean) {
  currentSettings.acrylic = enabled;
  document.getElementById("acrylic-on")!.classList.toggle("active", enabled);
  document.getElementById("acrylic-off")!.classList.toggle("active", !enabled);
  const t = (currentSettings.theme || THEME_DEFAULT) as Theme;
  void syncMaterial(t, resolveTheme(t) === "light", enabled);
}
document.getElementById("acrylic-on")!.addEventListener("click", () => { setAcrylic(true); saveSettings(); });
document.getElementById("acrylic-off")!.addEventListener("click", () => { setAcrylic(false); saveSettings(); });
function setKeepRecordings(enabled: boolean) {
  currentSettings.keepRecordings = enabled;
  document.getElementById("keep-recordings-on")!.classList.toggle("active", enabled);
  document.getElementById("keep-recordings-off")!.classList.toggle("active", !enabled);
}
document.getElementById("keep-recordings-on")!.addEventListener("click", () => { setKeepRecordings(true); saveSettings(); });
document.getElementById("keep-recordings-off")!.addEventListener("click", () => { setKeepRecordings(false); saveSettings(); });

// Other apps' audio while dictating (pause / mute / lower / nothing).
const mediaButtons = [...document.querySelectorAll<HTMLButtonElement>("[data-media]")];
function setMediaMode(mode: string) {
  currentSettings.mediaWhileDictating = ["pause", "mute", "lower", "off"].includes(mode) ? mode : "pause";
  for (const button of mediaButtons) {
    const active = button.dataset.media === currentSettings.mediaWhileDictating;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  }
}
for (const button of mediaButtons) {
  button.addEventListener("click", () => { setMediaMode(button.dataset.media!); saveSettings(); });
}

// Editing strength and Prompt Mode's own model.
function setAiEditing(editing: string) {
  currentSettings.aiEditing = editing === "light" ? "light" : "clean";
  document.getElementById("ai-editing-clean")!.classList.toggle("active", currentSettings.aiEditing === "clean");
  document.getElementById("ai-editing-light")!.classList.toggle("active", currentSettings.aiEditing === "light");
}
document.getElementById("ai-editing-clean")!.addEventListener("click", () => { setAiEditing("clean"); saveSettings(); });
document.getElementById("ai-editing-light")!.addEventListener("click", () => { setAiEditing("light"); saveSettings(); });
function renderPromptModel() {
  const custom = currentSettings.promptModelMode === "custom";
  const gemini = currentSettings.promptProvider === "gemini";
  document.getElementById("prompt-model-same")!.classList.toggle("active", !custom);
  document.getElementById("prompt-model-custom")!.classList.toggle("active", custom);
  document.getElementById("prompt-provider-groq")!.classList.toggle("active", !gemini);
  document.getElementById("prompt-provider-gemini")!.classList.toggle("active", gemini);
  document.getElementById("prompt-provider-row")!.classList.toggle("hidden", !custom);
  document.getElementById("prompt-groq-row")!.classList.toggle("hidden", !custom || gemini);
  document.getElementById("prompt-gemini-row")!.classList.toggle("hidden", !custom || !gemini);
}
const setPromptField = (apply: () => void) => () => { apply(); renderPromptModel(); saveSettings(); };
document.getElementById("prompt-model-same")!.addEventListener("click", setPromptField(() => { currentSettings.promptModelMode = "same"; }));
document.getElementById("prompt-model-custom")!.addEventListener("click", setPromptField(() => { currentSettings.promptModelMode = "custom"; }));
document.getElementById("prompt-provider-groq")!.addEventListener("click", setPromptField(() => { currentSettings.promptProvider = "groq"; }));
document.getElementById("prompt-provider-gemini")!.addEventListener("click", setPromptField(() => { currentSettings.promptProvider = "gemini"; }));
const promptModelSelect = document.getElementById("prompt-model-select") as HTMLSelectElement;
promptModelSelect.addEventListener("change", () => { currentSettings.promptAiModel = promptModelSelect.value; saveSettings(); });

document.getElementById("ai-provider-local")!.addEventListener("click", () => {
  setAiProvider("local");
  saveSettings();
});
document.getElementById("ai-provider-groq")!.addEventListener("click", () => {
  setAiProvider("groq");
  saveSettings();
});
document.getElementById("ai-provider-gemini")!.addEventListener("click", () => {
  setAiProvider("gemini");
  saveSettings();
});

aiOn.addEventListener("click", () => {
  setAiEnabled(true);
  saveSettings();
  void refreshAiModels();
});

bgOff.addEventListener("click", () => {
  setBackgroundMode(false);
  saveSettings();
});
bgOn.addEventListener("click", () => {
  setBackgroundMode(true);
  saveSettings();
});
autostartOff.addEventListener("click", () => {
  setAutostart(false);
  saveSettings();
});
autostartOn.addEventListener("click", () => {
  setAutostart(true);
  saveSettings();
});

themeLight.addEventListener("click", () => {
  setTheme("light");
  saveSettings();
});
themeDark.addEventListener("click", () => {
  setTheme("dark");
  saveSettings();
});
themeSystem.addEventListener("click", () => {
  setTheme("system");
  saveSettings();
});

aiModelSelect.addEventListener("change", () => {
  setAiModel(aiModelSelect.value);
  saveSettings();
});

aiProfileCleanup.addEventListener("click", () => {
  setAiProfile("cleanup");
  saveSettings();
});

aiProfilePrompt.addEventListener("click", () => {
  setAiProfile("prompt");
  saveSettings();
});

aiToneDefault.addEventListener("click", () => { setAiTone("default"); saveSettings(); });
aiToneFormal.addEventListener("click", () => { setAiTone("formal"); saveSettings(); });
aiToneCasual.addEventListener("click", () => { setAiTone("casual"); saveSettings(); });
aiToneConcise.addEventListener("click", () => { setAiTone("concise"); saveSettings(); });
aiStyleDefault.addEventListener("click", () => { setAiFormat("default"); saveSettings(); });
aiStyleBullets.addEventListener("click", () => { setAiFormat("bullets"); saveSettings(); });
aiStyleParagraphs.addEventListener("click", () => { setAiFormat("paragraphs"); saveSettings(); });
aiStyleRaw.addEventListener("click", () => { setAiFormat("raw"); saveSettings(); });
aiCustomInstructions.addEventListener("change", () => saveSettings());

autoContextOverride.addEventListener("change", () => {
  currentSettings.autoContextOverride = autoContextOverride.value;
  saveSettings();
});

presetEmail.addEventListener("click", () => applyPreset("formal", "paragraphs"));
presetChat.addEventListener("click", () => applyPreset("casual", "default"));
presetNotes.addEventListener("click", () => applyPreset("default", "bullets"));
presetBrief.addEventListener("click", () => applyPreset("concise", "default"));
presetReset.addEventListener("click", () => applyPreset("default", "default"));

aiProfileAuto.addEventListener("click", () => {
  setAiProfile("auto");
  saveSettings();
});

aiFormatNatural.addEventListener("click", () => {
  setAiPromptFormat("natural");
  saveSettings();
});

aiFormatStructured.addEventListener("click", () => {
  setAiPromptFormat("structured");
  saveSettings();
});

modelFast.addEventListener("click", () => {
  setCloudModel("fast");
  saveSettings();
});

modelAccurate.addEventListener("click", () => {
  setCloudModel("accurate");
  saveSettings();
});



// --- Hotkey capture ---------------------------------------------------------
const MODIFIER_KEYS = new Set(["Control", "Shift", "Alt", "Meta", "OS"]);

/// Modifiers currently held, in Tauri accelerator order. `e.metaKey` maps to
/// Super (the Windows key), NOT CmdOrCtrl.
///
/// On Windows, Ctrl+Alt is delivered as AltGr: for keys that have an AltGr
/// character on the active layout (e.g. H→ḥ, Q→æ) the letter keydown reports
/// `ctrlKey=false, altKey=false` but `AltGraph=true`. Treat AltGr as its
/// physical components — Ctrl+Alt — so those combos capture like any other.
function modifiersFromEvent(e: KeyboardEvent): string[] {
  const altGraph = e.getModifierState("AltGraph");
  const mods: string[] = [];
  if (e.ctrlKey || altGraph) mods.push("CmdOrCtrl");
  if (e.altKey || altGraph) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  return mods;
}

/// Map a physical `KeyboardEvent.code` to a Tauri accelerator key token,
/// layout- and Shift-independent. Returns `null` for keys we don't support as
/// hotkey targets (so we can reject them with clear guidance instead of
/// emitting an accelerator the backend can't register).
function codeToKeyToken(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3); // KeyD -> D
  if (/^Digit[0-9]$/.test(code)) return code.slice(5); // Digit1 -> 1
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code; // F1..F24
  switch (code) {
    case "Space":
      return "Space";
    case "ArrowUp":
      return "Up";
    case "ArrowDown":
      return "Down";
    case "ArrowLeft":
      return "Left";
    case "ArrowRight":
      return "Right";
    case "Home":
      return "Home";
    case "End":
      return "End";
    case "PageUp":
      return "PageUp";
    case "PageDown":
      return "PageDown";
    case "Insert":
      return "Insert";
    case "Delete":
      return "Delete";
    default:
      return null;
  }
}

function toDisplay(accel: string): string {
  return accel.replace("CmdOrCtrl", "Ctrl").replace("Super", "Win").split("+").join(" + ");
}

/// A capture control bound to one hotkey (primary or secondary). Reuses the
/// shared normalization/AltGr/suspend logic; only the DOM elements, the bind
/// command, and the current-value accessor differ per instance.
interface HotkeyCaptureConfig {
  display: HTMLElement;
  status: HTMLElement;
  changeBtn: HTMLButtonElement;
  setCommand: string; // "set_hotkey" | "set_secondary_hotkey"
  getCurrent: () => string;
  onSet: (accepted: string) => void;
  onCurrentRender?: () => void; // optional override for how the idle value renders
}
let activeCaptureCancel: (() => Promise<void>) | null = null;

function createHotkeyCapture(config: HotkeyCaptureConfig) {
  let capturing = false;

  const renderCurrent = () => {
    if (config.onCurrentRender) config.onCurrentRender();
    else renderKeycaps(config.display, config.getCurrent());
  };
  const setStatus = (msg: string) => {
    config.status.textContent = msg;
  };
  const clearStatus = () => {
    if (config.status.textContent) config.status.textContent = "";
  };
  const renderPreview = (mods: string[], key: string | null) => {
    const parts = key ? [...mods, key] : [...mods, "…"];
    renderKeycaps(config.display, parts.join("+"), "", true);
  };

  async function onKeydown(e: KeyboardEvent): Promise<void> {
    if (!capturing) return;
    e.preventDefault();
    e.stopPropagation();

    if (e.key === "Escape") {
      await cancel();
      return;
    }

    const mods = modifiersFromEvent(e);
    if (MODIFIER_KEYS.has(e.key)) {
      renderPreview(mods, null);
      setStatus("Listening… now press a key (Esc to cancel).");
      return;
    }

    const key = codeToKeyToken(e.code);
    if (key === null) {
      setStatus("That key can't be used — try a letter, number, F-key, arrow, or Space.");
      return;
    }
    if (mods.length === 0) {
      renderPreview([], key);
      setStatus("Add a modifier — Ctrl, Alt, or Shift — then this key.");
      return;
    }

    const accel = [...mods, key].join("+");
    renderPreview(mods, key);
    await commit(accel);
  }

  async function commit(accel: string): Promise<void> {
    endListening();
    try {
      const accepted = await invoke<string>(config.setCommand, { accelerator: accel });
      config.onSet(accepted);
      renderCurrent();
      setStatus(`Hotkey set to ${toDisplay(accepted)}.`);
    } catch (err) {
      console.error(`[Onyx] ${config.setCommand} failed:`, err);
      renderCurrent();
      setStatus(String(err));
      await invoke("resume_hotkeys").catch(() => {});
    }
  }

  async function cancel(): Promise<void> {
    endListening();
    try {
      await invoke("resume_hotkeys"); // re-arm the hotkeys we suspended for capture
    } catch (err) {
      console.error("[Onyx] resume_hotkeys failed:", err);
    }
    renderCurrent();
    clearStatus();
  }

  function endListening(): void {
    capturing = false;
    if (activeCaptureCancel === cancel) activeCaptureCancel = null;
    config.changeBtn.textContent = "Change";
    window.removeEventListener("keydown", onKeydown, true);
  }

  async function start(): Promise<void> {
    if (activeCaptureCancel) await activeCaptureCancel();
    config.changeBtn.textContent = "Listening…";
    setStatus("Listening… hold your modifiers and press a key (Esc to cancel).");
    renderPreview([], null);
    try {
      await invoke("suspend_hotkeys"); // stop the active hotkeys from eating keys
    } catch (err) {
      console.error("[Onyx] suspend_hotkeys failed:", err);
      config.changeBtn.textContent = "Change";
      renderCurrent();
      setStatus(String(err));
      return;
    }
    capturing = true;
    activeCaptureCancel = cancel;
    window.addEventListener("keydown", onKeydown, true);
  }

  return {
    start: () => void start(),
    cancel: () => void cancel(),
    isCapturing: () => capturing,
    clearStatus,
  };
}

const primaryCapture = createHotkeyCapture({
  display: hotkeyDisplay,
  status: hotkeyStatus,
  changeBtn: hotkeyChangeBtn,
  setCommand: "set_hotkey",
  getCurrent: () => currentSettings.hotkey,
  onSet: (accepted) => {
    currentSettings.hotkey = accepted;
    shortcutModePicker.refresh();
    window.dispatchEvent(new CustomEvent("onyx:hotkey", { detail: accepted }));
  },
});

hotkeyChangeBtn.addEventListener("click", () => {
  if (primaryCapture.isCapturing()) primaryCapture.cancel();
  else primaryCapture.start();
});

hotkeyResetBtn.addEventListener("click", async () => {
  if (primaryCapture.isCapturing()) primaryCapture.cancel();
  try {
    const accepted = await invoke<string>("set_hotkey", {
      accelerator: "CmdOrCtrl+Shift+Space",
    });
    currentSettings.hotkey = accepted;
    renderKeycaps(hotkeyDisplay, accepted);
    hotkeyStatus.textContent = "Hotkey reset to Ctrl+Shift+Space.";
    window.dispatchEvent(new CustomEvent("onyx:hotkey", { detail: accepted }));
  } catch (err) {
    hotkeyStatus.textContent = String(err);
  }
});

// --- Secondary (AI) hotkey --------------------------------------------------
function renderSecondaryHotkey(): void {
  const v = currentSettings.hotkeySecondary;
  renderKeycaps(hotkey2Display, v || "", "Not set");
  hotkey2ClearBtn.disabled = !v;
}

function renderSecondaryProfile(): void {
  const p = currentSettings.secondaryProfile || "prompt";
  secondaryProfileCleanup.classList.toggle("active", p === "cleanup");
  secondaryProfilePrompt.classList.toggle("active", p === "prompt");
  secondaryProfileAuto.classList.toggle("active", p === "auto");
}

const secondaryCapture = createHotkeyCapture({
  display: hotkey2Display,
  status: hotkey2Status,
  changeBtn: hotkey2ChangeBtn,
  setCommand: "set_secondary_hotkey",
  getCurrent: () => currentSettings.hotkeySecondary || "",
  onSet: (accepted) => {
    currentSettings.hotkeySecondary = accepted;
    renderSecondaryHotkey();
  },
  // Unset renders "Not set" rather than an empty box (used on cancel/idle).
  onCurrentRender: renderSecondaryHotkey,
});

hotkey2ChangeBtn.addEventListener("click", () => {
  if (secondaryCapture.isCapturing()) secondaryCapture.cancel();
  else secondaryCapture.start();
});

hotkey2ClearBtn.addEventListener("click", async () => {
  if (secondaryCapture.isCapturing()) secondaryCapture.cancel();
  try {
    await invoke("clear_secondary_hotkey");
    currentSettings.hotkeySecondary = "";
    renderSecondaryHotkey();
    hotkey2Status.textContent = "AI hotkey cleared.";
  } catch (err) {
    hotkey2Status.textContent = String(err);
  }
});

function wireSecondaryProfile(btn: HTMLButtonElement, profile: string): void {
  btn.addEventListener("click", async () => {
    try {
      await invoke("set_secondary_profile", { profile });
      currentSettings.secondaryProfile = profile;
      renderSecondaryProfile();
    } catch (err) {
      hotkey2Status.textContent = String(err);
    }
  });
}
wireSecondaryProfile(secondaryProfileCleanup, "cleanup");
wireSecondaryProfile(secondaryProfilePrompt, "prompt");
wireSecondaryProfile(secondaryProfileAuto, "auto");

const writeOff = document.getElementById("write-off") as HTMLButtonElement;
const writeOn = document.getElementById("write-on") as HTMLButtonElement;
const writeModel = document.getElementById("write-model-select") as HTMLSelectElement;
const writeStatus = document.getElementById("write-status")!;
function renderWriteMode(): void {
  const enabled = !!currentSettings.writeEnabled;
  writeOff.classList.toggle("active", !enabled);
  writeOn.classList.toggle("active", enabled);
  writeOff.setAttribute("aria-pressed", String(!enabled));
  writeOn.setAttribute("aria-pressed", String(enabled));
  document.getElementById("write-options")!.classList.toggle("hidden", !enabled);
  renderKeycaps(document.getElementById("write-hotkey-display")!, currentSettings.writeHotkey || "CmdOrCtrl+Shift+W");
  writeModel.value = currentSettings.writeModel || currentSettings.aiModel || AI_MODEL_DEFAULT;
  syncCustomSelectDisplay(writeModel);
  updateAiKeyWarning();
}
async function setWriteEnabled(enabled: boolean): Promise<void> {
  if (activeCaptureCancel) await activeCaptureCancel();
  writeOn.disabled = writeOff.disabled = true;
  try {
    await invoke("set_write_enabled", { enabled });
    currentSettings.writeEnabled = enabled;
    renderWriteMode();
    writeStatus.textContent = enabled ? (currentSettings.groqApiKey.trim() ? "Write Mode is ready. Select text in another app to begin." : "Write Mode is on. Add your Groq API key to begin.") : "Write Mode is off.";
  } catch (err) {
    writeStatus.textContent = String(err);
    // Keep setup available when a default shortcut is taken, so it can be changed.
    document.getElementById("write-options")!.classList.remove("hidden");
  }
  finally { writeOn.disabled = writeOff.disabled = false; }
}
writeOff.addEventListener("click", () => void setWriteEnabled(false));
writeOn.addEventListener("click", () => void setWriteEnabled(true));
writeModel.addEventListener("change", () => {
  currentSettings.writeModel = writeModel.value;
  renderAiModelChoices();
  void saveSettings().catch((err) => { writeStatus.textContent = String(err); });
});
const writeCapture = createHotkeyCapture({
  display: document.getElementById("write-hotkey-display")!, status: document.getElementById("write-hotkey-status")!,
  changeBtn: document.getElementById("write-hotkey-change") as HTMLButtonElement,
  setCommand: "set_write_hotkey", getCurrent: () => currentSettings.writeHotkey || "CmdOrCtrl+Shift+W",
  onSet: (accepted) => { currentSettings.writeHotkey = accepted; },
});
document.getElementById("write-hotkey-change")!.addEventListener("click", () => writeCapture.isCapturing() ? writeCapture.cancel() : writeCapture.start());
const pasteCapture = createHotkeyCapture({
  display: pasteHotkeyDisplay, status: pasteHotkeyStatus,
  changeBtn: document.getElementById("paste-hotkey-change") as HTMLButtonElement,
  setCommand: "set_paste_last_hotkey", getCurrent: () => currentSettings.pasteLastHotkey || "",
  onSet: (accepted) => { currentSettings.pasteLastHotkey = accepted; currentSettings.pasteLastEnabled = true; renderPasteHotkey(); },
  onCurrentRender: renderPasteHotkey,
});
document.getElementById("paste-hotkey-change")!.addEventListener("click", () => pasteCapture.isCapturing() ? pasteCapture.cancel() : pasteCapture.start());
pasteHotkeyClear.addEventListener("click", async () => {
  if (pasteCapture.isCapturing()) pasteCapture.cancel();
  try {
    await invoke("clear_paste_last_hotkey");
    currentSettings.pasteLastHotkey = "";
    renderPasteHotkey();
    pasteHotkeyStatus.textContent = "Paste again is off. Press Change to set a shortcut.";
  } catch (err) {
    pasteHotkeyStatus.textContent = String(err);
  }
});
let writeActive = false;
listen<boolean>("write-mode-state", (event) => { writeActive = event.payload; });

// Label reflecting the true recording state, so the transient mic notice can
// restore to it instead of blindly resetting to "Ready" mid-recording.
let recordingLabel = "Ready";
let preparationPollPending = false;
let lastLocalPreparing = true;
let lastLocalPollAt = 0;
async function refreshLocalPreparation() {
  if (!currentSettings || preparationPollPending || currentRecordingState !== "Ready") return;
  preparationPollPending = true;
  lastLocalPollAt = performance.now();
  try {
    const engine = currentSettings.engine;
    const status = await invoke<{ preparing: boolean; gpuRecovery: boolean; device: { backend: string; name: string; streaming: boolean; gpu: boolean } | null }>("get_local_model_status");
    const pending = status.preparing;
    lastLocalPreparing = pending;
    if (engine !== currentSettings.engine || currentRecordingState !== "Ready") return;
    const note = document.getElementById("engine-device-note");
    if (note) {
      let nextNote: string;
      if (engine === "cloud") nextNote = "Cloud · Groq";
      else if (status.device) {
        const gpu = status.device.gpu;
        const name = status.device.name.trim().replace("GeForce ", "").replace(" Laptop GPU", "").replace(" Graphics", "");
        nextNote = gpu ? `GPU · ${name}${status.device.streaming ? " · Streaming" : ""}` : status.gpuRecovery ? "CPU · GPU recovery" : "CPU";
      } else nextNote = pending ? "Loading model · you can dictate now" : "Automatic GPU / CPU";
      if (note.textContent !== nextNote) note.textContent = nextNote;
    }
    recordingLabel = "Ready";
    if (statusDot.className !== "ready") statusDot.className = "ready";
    if (statusIndicator.className !== "ready") statusIndicator.className = "ready";
    if (micNoticeTimer === undefined && statusText.textContent !== recordingLabel) statusText.textContent = recordingLabel;
  } catch { /* Recording-state events remain authoritative if the bridge reloads. */ }
  finally { preparationPollPending = false; }
}
window.setInterval(() => {
  if (!pageOnScreen()) return;
  const onEngine = document.getElementById("section-engine")?.classList.contains("active");
  if (!onEngine && !lastLocalPreparing && performance.now() - lastLocalPollAt < 4000) return;
  void refreshLocalPreparation();
}, 500);

// Brief notice when the active input device changes or falls back
let micNoticeTimer: number | undefined;
listen<{ device: string; fellBack: boolean }>("mic-changed", (event) => {
  const { device, fellBack } = event.payload;
  statusText.textContent = fellBack ? `Switched to ${device}` : `Using ${device}`;
  if (micNoticeTimer !== undefined) clearTimeout(micNoticeTimer);
  micNoticeTimer = window.setTimeout(() => {
    statusText.textContent = recordingLabel;
  }, 2000);
});

// Listen for recording state changes
listen<string>("recording-state", (event) => {
  const state = event.payload;
  currentRecordingState = state;
  syncClearDataState();
  statusDot.className = "";
  statusIndicator.className = "";
  // A real state transition takes authority over any pending mic notice.
  if (micNoticeTimer !== undefined) {
    clearTimeout(micNoticeTimer);
    micNoticeTimer = undefined;
  }
  if (state === "Recording") {
    statusDot.classList.add("recording");
    statusIndicator.classList.add("recording");
    recordingLabel = writeActive ? "Write Mode: speak your edit" : "Recording...";
  } else if (state === "Transcribing") {
    statusDot.classList.add("transcribing");
    statusIndicator.classList.add("transcribing");
    recordingLabel = writeActive ? "Write Mode: processing edit..." : "Transcribing...";
  } else {
    statusDot.classList.add("ready");
    statusIndicator.classList.add("ready");
    recordingLabel = "Ready";
  }
  statusText.textContent = recordingLabel;
});

// Listen for download progress. Routes to whichever engine's bar is currently downloading,
// so the Whisper and Parakeet fills never cross-update.
listen<DownloadProgress>("download-progress", (event) => {
  const { percent } = event.payload;
  const pct = Math.min(100, Math.max(0, percent));
  const pctStr = `${pct.toFixed(0)}%`;
  if (activeProgressFill) {
    activeProgressFill.style.width = `${pct}%`;
  } else if (cohereDownloading) {
    cohereProgressFill.style.width = `${pct}%`;
  } else if (parakeetDownloading) {
    parakeetProgressFill.style.width = `${pct}%`;
  } else if (whisperDownloading) {
    progressFill.style.width = `${pct}%`;
  }

  if (cohereDownloading && cohereDownloadBtn.disabled) {
    cohereDownloadBtn.textContent = `Downloading… ${pctStr}`;
  } else if (parakeetDownloading && parakeetDownloadBtn.disabled) {
    parakeetDownloadBtn.textContent = `Downloading… ${pctStr}`;
  } else if (whisperDownloading && (downloadBtn as HTMLButtonElement).disabled) {
    downloadBtn.textContent = `Downloading… ${pctStr}`;
  }
});

// Listen for history updates
listen("history-updated", () => {
  loadHistory();
});
listen("recovery-updated", () => { void loadRecoveryRecordings(); });

async function loadRecoveryRecordings() {
  const host = document.getElementById("recovery-recordings")!;
  try {
    const recordings = await invoke<{ id: string; bytes: number }[]>("get_recovery_recordings");
    host.replaceChildren();
    host.classList.toggle("hidden", recordings.length === 0);
    for (const recording of recordings) {
      const row = document.createElement("div");
      row.className = "recovery-recording";
      const label = document.createElement("span");
      label.textContent = `Recording saved after a recognition failure · ${(recording.bytes / 1048576).toFixed(1)} MB`;
      const retry = document.createElement("button");
      retry.className = "btn-primary";
      retry.textContent = "Retry";
      retry.title = "Use your current engine and cleanup settings; save the result to History";
      const dismiss = document.createElement("button");
      dismiss.className = "btn-secondary";
      dismiss.textContent = "Delete recording";
      retry.onclick = async () => {
        retry.disabled = dismiss.disabled = true;
        retry.textContent = "Recovering…";
        try {
          await invoke("retry_recording", { id: recording.id });
          showToast("Recovered transcript saved to History.");
          await loadHistory();
        } catch (error) { showToast(`Recording kept. ${String(error)}`, 6000); }
        finally { await loadRecoveryRecordings(); }
      };
      dismiss.onclick = async () => {
        dismiss.disabled = true;
        try { await invoke("delete_recovery_recording", { id: recording.id }); }
        catch (error) { showToast(String(error)); }
        finally { await loadRecoveryRecordings(); }
      };
      row.append(label, retry, dismiss);
      host.append(row);
    }
  } catch (error) { console.warn("Could not list recovery recordings", error); }
}

// Listen for backend toasts (e.g. transcript integrity check warning)
listen<string>("show-toast", (event) => {
  if (event.payload) {
    showToast(event.payload, 6000);
  }
});

let visibleHistoryCount = 50;
// Whether the main window is really on screen. WebView2 keeps reporting
// "visible" while Onyx sits hidden in the tray, so Rust announces native
// show/hide; a focus counts as shown too (a second launch reveals the
// window with raw Win32). Background polls run only while this is true.
let mainWindowShown = true;
void listen<boolean>("main-window-visible", (e) => { mainWindowShown = e.payload; });
window.addEventListener("focus", () => { mainWindowShown = true; });
function pageOnScreen() { return mainWindowShown && document.visibilityState === "visible"; }

let cachedHistory: History | null = null;
let historyEpoch = 0;
let historyLoadGeneration = 0;
let resolveInitialHistoryFrame!: () => void;
const initialHistoryFrame = new Promise<void>(resolve => { resolveInitialHistoryFrame = resolve; });


// Transient toast with a 5s Undo window. onExpire fires if the user does not
// click Undo before the window closes (used to commit a delete to disk).
function showUndoToast(
  message: string,
  onUndo: () => void,
  onExpire: () => void,
  ms = 5000,
) {
  const toast = document.createElement("div");
  toast.className = "undo-toast";

  const msg = document.createElement("span");
  msg.textContent = message;

  const undoBtn = document.createElement("button");
  undoBtn.className = "undo-toast-btn";
  undoBtn.textContent = "Undo";

  toast.appendChild(msg);
  toast.appendChild(undoBtn);
  document.body.appendChild(toast);

  let done = false;
  const timer = window.setTimeout(() => {
    if (done) return;
    done = true;
    toast.remove();
    onExpire();
  }, ms);

  undoBtn.onclick = () => {
    if (done) return;
    done = true;
    clearTimeout(timer);
    toast.remove();
    onUndo();
  };
}

function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

// Escape the text for safe innerHTML, then wrap case-insensitive matches of
// `query` in a highlight span. Query regex-special chars are escaped.
// ── History search: whole words, any order ─────────────────────────────────
// A dictation matches when every search term starts a word in it (so "cat"
// finds "cat" and "cats", never "education"; "run" finds "running" while you
// type). Terms can come in any order; "quoted text" must appear as written.
// Case, and curly versus straight apostrophes, never matter.
const normalizeQuotes = (s: string) => s.replace(/[‘’ʼ]/g, "'");
const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
function searchTerms(query: string): RegExp[] {
  const terms: string[] = [];
  normalizeQuotes(query).replace(/"([^"]+)"|(\S+)/g, (_, phrase: string | undefined, word: string | undefined) => {
    const term = (phrase ?? word ?? "").trim();
    if (term) terms.push(term);
    return "";
  });
  // A term starts at a word boundary: not preceded by a letter or digit.
  return terms.map((t) => new RegExp(`(?<![\\p{L}\\p{N}])${escapeRegExp(t).replace(/\s+/g, "\\s+")}`, "giu"));
}
function matchesSearch(text: string, terms: RegExp[]): boolean {
  const t = normalizeQuotes(text);
  return terms.every((re) => { re.lastIndex = 0; return re.test(t); });
}
function highlightMatches(text: string, query: string): string {
  const terms = searchTerms(query);
  if (terms.length === 0) return escapeHtml(text);
  // Same-length normalisation, so match offsets apply to the original text.
  const t = normalizeQuotes(text);
  const ranges: [number, number][] = [];
  for (const re of terms) {
    re.lastIndex = 0;
    for (const m of t.matchAll(re)) if (m[0]) ranges.push([m.index!, m.index! + m[0].length]);
  }
  ranges.sort((a, b) => a[0] - b[0]);
  let out = "", at = 0;
  for (const [start, end] of ranges) {
    if (end <= at) continue;
    const from = Math.max(start, at);
    out += escapeHtml(text.slice(at, from)) + `<mark class="search-hl">${escapeHtml(text.slice(from, end))}</mark>`;
    at = end;
  }
  return out + escapeHtml(text.slice(at));
}

let selectedHistoryId = "";
/** "now", "4m ago", "3h ago", "2d ago", then a short date. */
function shortAgo(seconds: number): string {
  const diff = Math.max(0, Date.now() / 1000 - seconds);
  if (diff < 60) return "now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  if (diff < 7 * 86400) return `${Math.floor(diff / 86400)}d ago`;
  return new Date(seconds * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}
let historyAudioOnly = false;
function selectHistory(id: string) {
  selectedHistoryId = id;
  transcriptionFeed.querySelectorAll<HTMLElement>(".history-row").forEach((row) =>
    row.classList.toggle("selected", row.dataset.id === id));
  const item = cachedHistory?.items.find((i) => i.id === id);
  window.dispatchEvent(new CustomEvent("onyx:history-select", { detail: item || null }));
}
function deleteHistoryItem(id: string) {
  const epoch = historyEpoch;
  const items2 = cachedHistory!.items;
  const idx = items2.findIndex(i => i.id === id);
  if (idx === -1) return;
  const [removed] = items2.splice(idx, 1);
  if (selectedHistoryId === id) selectHistory(items2[idx]?.id || items2[idx - 1]?.id || "");
  loadHistory(false);
  showUndoToast(
    "Transcription deleted",
    () => {
      if (epoch !== historyEpoch) return;
      cachedHistory!.items.splice(idx, 0, removed);
      loadHistory(false);
      selectHistory(removed.id);
    },
    () => {
      if (epoch !== historyEpoch) return;
      invoke("delete_transcription", { id: removed.id }).catch(err => console.error(err));
    },
  );
}
(window as unknown as Record<string, unknown>).__onyxHistory = {
  delete: deleteHistoryItem,
  reload: () => loadHistory(true),
  update: (id: string, text: string) => {
    const item = cachedHistory?.items.find((i) => i.id === id);
    if (item) { item.text = text; item.word_count = text.split(/\s+/).filter(Boolean).length; }
    loadHistory(false);
    selectHistory(id);
  },
};
window.addEventListener("onyx:select-history", (e) => selectHistory((e as CustomEvent<string>).detail));

async function loadHistory(forceFetch = true) {
  if (forceFetch) void loadRecoveryRecordings();
  if (forceFetch || !cachedHistory) {
    const generation = ++historyLoadGeneration;
    const fetched = await invoke<History>("get_history");
    if (generation !== historyLoadGeneration) return;
    cachedHistory = fetched;
    visibleHistoryCount = 50;
    await refreshAudioIds();
  }
  window.dispatchEvent(new CustomEvent("onyx:history", { detail: cachedHistory }));

  const history = cachedHistory;
  // Home totals always describe the whole history: the History search box
  // filters the list only, never these numbers.
  renderHomeTotals(history.items);

  transcriptionFeed.innerHTML = "";

  if (forceFetch) {
    transcriptionFeed.scrollTop = 0;
  }

  if (history.items.length === 0) {
    transcriptionFeed.innerHTML = '<div style="color: var(--text-tertiary); font-size: 13px; text-align: center; padding: 20px;">No transcriptions yet.</div>';
    const summary = document.getElementById("history-summary");
    if (summary) summary.textContent = "0 dictations";
    selectHistory("");
    resolveInitialHistoryFrame();
    return;
  }

  // Apply the search filter (case-insensitive substring); everything below
  // operates on the filtered set so stats/count/pagination reflect it.
  const query = historyQuery.trim();
  const filtered = filterHistory(history.items);

  if (filtered.length === 0) {
    transcriptionFeed.innerHTML = `<div style="color: var(--text-tertiary); font-size: 13px; text-align: center; padding: 20px;">No transcriptions match &ldquo;${escapeHtml(historyQuery.trim())}&rdquo;.</div>`;
    const summary = document.getElementById("history-summary");
    if (summary) summary.textContent = "No matches";
    selectHistory("");
    resolveInitialHistoryFrame();
    return;
  }

  // Group and render only the visible subset of items
  const itemsToRender = filtered.slice(0, visibleHistoryCount);
  const feedFragment = document.createDocumentFragment();
  for (const item of itemsToRender) {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "history-row";
    row.dataset.id = item.id;
    row.setAttribute("role", "option");
    row.classList.toggle("selected", item.id === selectedHistoryId);

    const titleEl = document.createElement("span");
    titleEl.className = "history-row-text";
    if (query) titleEl.innerHTML = highlightMatches(item.text, query);
    else titleEl.textContent = item.text;

    const timeEl = document.createElement("span");
    timeEl.className = "history-row-time";
    timeEl.textContent = shortAgo(item.timestamp);
    timeEl.title = new Date(item.timestamp * 1000).toLocaleString();

    const meta = document.createElement("span");
    meta.className = "history-row-meta";
    meta.textContent = item.app ? `Dictation · ${item.app}` : `Dictation · ${item.word_count.toLocaleString()} words`;
    if (audioIds.has(item.id)) {
      const badge = document.createElement("span");
      badge.className = "history-row-audio";
      badge.title = "Recording kept";
      badge.appendChild(icon("Mic01Icon", 12));
      meta.append(badge);
    }

    row.append(titleEl, timeEl, meta);
    row.addEventListener("click", () => selectHistory(item.id));
    // Warm the recording's waveform while the pointer rests on the row (or
    // keyboard focus arrives), so it is ready by the time the row opens.
    row.addEventListener("pointerenter", () => prefetchRecording(item.id));
    row.addEventListener("focus", () => prefetchRecording(item.id));
    feedFragment.appendChild(row);
  }

  // Render a clean pagination button if there are more items remaining
  if (filtered.length > visibleHistoryCount) {
    const loadMoreBtn = document.createElement("button");
    loadMoreBtn.className = "load-more-btn";
    loadMoreBtn.textContent = "Load Older Transcriptions";
    
    loadMoreBtn.addEventListener("click", () => {
      visibleHistoryCount += 50;
      loadHistory(false); // Quick render from cache without another Tauri IPC call!
    });
    
    feedFragment.appendChild(loadMoreBtn);
  }
  transcriptionFeed.appendChild(feedFragment);

  if (!filtered.some((i) => i.id === selectedHistoryId)) selectHistory(filtered[0]?.id || "");
  else selectHistory(selectedHistoryId);
  const summary = document.getElementById("history-summary");
  if (summary) summary.textContent = `${filtered.length.toLocaleString()} dictation${filtered.length === 1 ? "" : "s"}`;
  resolveInitialHistoryFrame();
}

/** Home's three totals, from every saved dictation. Pace is real words per
 * minute of speech, the same figure Insights reports. */
function renderHomeTotals(items: TranscriptionItem[]) {
  const words = items.reduce((n, i) => n + i.word_count, 0);
  const seconds = items.reduce((n, i) => n + i.duration_secs, 0);
  statCount.textContent = items.length.toLocaleString();
  statWords.textContent = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 }).format(words);
  statWords.title = `${words.toLocaleString()} words`;
  statWpm.textContent = seconds > 0 ? String(Math.round(words / (seconds / 60))) : "0";
}

// ── Custom Vocabulary & Text Replacements ───────────────────

interface ReplacementEntry {
  find: string;
  replace: string;
  case_sensitive: boolean;
}

interface DictionaryData {
  vocabulary_hints: string[];
  replacements: ReplacementEntry[];
  entries: VocabularyEntry[];
}

// Spelling Hints selectors
// Text Replacements selectors
const replaceFindInput = document.getElementById("replace-find") as HTMLInputElement;
const replaceWithInput = document.getElementById("replace-with") as HTMLInputElement;
const replaceCaseCheckbox = document.getElementById("replace-case") as HTMLInputElement;
const replaceAddBtn = document.getElementById("replace-add-btn")!;
const dictReplacementsList = document.getElementById("dict-replacements-list")!;

async function loadDictionary() {
  const data = await invoke<DictionaryData>("get_dictionary");
  
  renderVocabulary(data.entries || []);

  // 2. Render Text Replacements List
  dictReplacementsList.innerHTML = "";
  const replacements = data.replacements || [];
  
  replacements.forEach((entry, index) => {
    const row = document.createElement("div");
    row.className = "replacement-row";

    const findSpan = document.createElement("div");
    findSpan.className = "col-find";
    findSpan.textContent = entry.find;

    const arrowDiv = document.createElement("div");
    arrowDiv.className = "col-arrow";
    arrowDiv.innerHTML = "&rarr;";

    const replaceSpan = document.createElement("div");
    replaceSpan.className = "col-replace";
    replaceSpan.textContent = entry.replace;

    const optsSpan = document.createElement("div");
    optsSpan.className = "col-opts";
    optsSpan.textContent = entry.case_sensitive ? "Exact case" : "Any case";
    optsSpan.title = entry.case_sensitive
      ? "Only expands when the capital letters match exactly"
      : "Expands whatever the capital letters";

    const actions = document.createElement("div");
    actions.className = "col-action";

    const deleteBtn = document.createElement("button");
    deleteBtn.type = "button";
    deleteBtn.className = "row-action danger";
    deleteBtn.setAttribute("aria-label", `Delete the snippet ${entry.find}`);
    deleteBtn.textContent = "Delete";
    deleteBtn.onclick = async () => {
      await invoke("remove_replacement", { index });
      loadDictionary();
    };

    actions.appendChild(deleteBtn);
    row.appendChild(findSpan);
    row.appendChild(arrowDiv);
    row.appendChild(replaceSpan);
    row.appendChild(optsSpan);
    row.appendChild(actions);
    dictReplacementsList.appendChild(row);
  });
}

// Add Text Replacement Handler
replaceAddBtn.addEventListener("click", async () => {
  const find = replaceFindInput.value.trim();
  const replace = replaceWithInput.value.trim();
  if (!find) return;
  
  const caseSensitive = replaceCaseCheckbox.checked;
  await invoke("add_replacement", { find, replace, caseSensitive });
  
  replaceFindInput.value = "";
  replaceWithInput.value = "";
  replaceCaseCheckbox.checked = false;
  loadDictionary();
});

// Allow Enter keys on replacements inputs to submit
replaceFindInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") replaceWithInput.focus();
});

replaceWithInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") replaceAddBtn.click();
});

// ── App context rules (Auto-context per-app overrides) ───────

const CATEGORY_LABELS: Record<string, string> = {
  developer: "Developer",
  email: "Email",
  messaging: "Messaging",
  professional: "Professional",
  general: "General",
};

async function loadAppRules() {
  const rules = await invoke<AppRule[]>("get_app_rules");
  // Keep the local copy in sync: saveSettings() sends the whole Settings
  // object, so a stale appRules array would clobber backend-added rules.
  currentSettings.appRules = rules;
  appRulesList.innerHTML = "";

  if (rules.length === 0) {
    appRulesList.innerHTML = '<div style="color: var(--text-tertiary); font-size: 13px; text-align: center; padding: 20px;">No app rules yet.</div>';
    return;
  }

  rules.forEach((rule, index) => {
    const row = document.createElement("div");
    row.className = "dict-entry";

    const wordSpan = document.createElement("span");
    wordSpan.className = "dict-entry-word";
    const label = CATEGORY_LABELS[rule.category] || rule.category;
    // A rule may be app-only, app+title, or title-only (blank process → any app).
    let desc: string;
    if (rule.process_name && rule.title_contains) {
      desc = `${rule.process_name} · title contains "${rule.title_contains}"`;
    } else if (rule.process_name) {
      desc = rule.process_name;
    } else {
      desc = `Any app · title contains "${rule.title_contains}"`;
    }
    wordSpan.textContent = `${desc} → ${label}`;

    const actions = document.createElement("div");
    actions.className = "dict-entry-actions";

    const deleteBtn = document.createElement("button");
    deleteBtn.type = "button";
    deleteBtn.className = "row-action danger";
    deleteBtn.textContent = "Delete";
    deleteBtn.onclick = async () => {
      await invoke("remove_app_rule", { index });
      loadAppRules();
    };

    actions.appendChild(deleteBtn);
    row.appendChild(wordSpan);
    row.appendChild(actions);
    appRulesList.appendChild(row);
  });
}

// Add App Rule Handler
appRuleAddBtn.addEventListener("click", async () => {
  const processName = appRuleProcess.value.trim();
  const titleRaw = appRuleTitle.value.trim();
  if (!processName && !titleRaw) {
    showToast("Pick an app or enter a title filter first.");
    return;
  }
  try {
    await invoke("add_app_rule", {
      processName,
      titleContains: titleRaw === "" ? null : titleRaw,
      category: appRuleCategory.value,
    });
  } catch (e) {
    showToast(String(e));
    return;
  }
  appRuleProcess.value = "";
  appRuleTitle.value = "";
  closePicker();
  loadAppRules();
});

// Custom in-app dropdown for the app-rule process picker. Matches the app's dark surfaces
// instead of the OS-drawn datalist, and shows friendly names with the process name muted.
let runningAppsCache: RunningApp[] = [];
let pickerActiveIndex = -1; // index into the currently-rendered (filtered) items, -1 = none

function isPickerOpen(): boolean {
  return !appPickerPanel.classList.contains("hidden");
}

function closePicker() {
  appPickerPanel.classList.add("hidden");
  appPickerPanel.innerHTML = "";
  pickerActiveIndex = -1;
}

// Render the panel filtered by the current input value (case-insensitive substring against
// both display_name and process_name; empty input shows all). Empty result → hide entirely.
function renderPicker() {
  const query = appRuleProcess.value.trim().toLowerCase();
  const filtered = query === ""
    ? runningAppsCache
    : runningAppsCache.filter(
        (a) =>
          a.display_name.toLowerCase().includes(query) ||
          a.process_name.toLowerCase().includes(query),
      );

  appPickerPanel.innerHTML = "";
  if (filtered.length === 0) {
    closePicker();
    return;
  }

  pickerActiveIndex = -1;
  filtered.forEach((app) => {
    const item = document.createElement("div");
    item.className = "app-picker-item";

    const name = document.createElement("div");
    name.className = "app-picker-item-name";
    name.textContent = app.display_name;

    const proc = document.createElement("div");
    proc.className = "app-picker-item-proc";
    proc.textContent = app.process_name;

    item.appendChild(name);
    item.appendChild(proc);

    // mousedown + preventDefault so clicking an item doesn't blur-close the input first.
    item.addEventListener("mousedown", (e) => {
      e.preventDefault();
      appRuleProcess.value = app.process_name;
      closePicker();
    });

    appPickerPanel.appendChild(item);
  });

  appPickerPanel.classList.remove("hidden");
}

// Highlight the item at pickerActiveIndex and scroll it into view.
function setPickerActive(index: number) {
  const items = Array.from(appPickerPanel.children) as HTMLElement[];
  if (items.length === 0) return;
  items.forEach((el) => el.classList.remove("active"));
  pickerActiveIndex = ((index % items.length) + items.length) % items.length;
  const el = items[pickerActiveIndex];
  el.classList.add("active");
  el.scrollIntoView({ block: "nearest" });
}

// Fetch on focus so the picker reflects what's running right now each time it opens.
// Fails silently (empty list) so a backend hiccup never toasts or blocks free-text typing.
appRuleProcess.addEventListener("focus", async () => {
  try {
    runningAppsCache = await invoke<RunningApp[]>("list_running_apps");
  } catch {
    runningAppsCache = [];
  }
  renderPicker();
});

appRuleProcess.addEventListener("input", () => {
  renderPicker();
});

appRuleProcess.addEventListener("keydown", (e) => {
  if (isPickerOpen()) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setPickerActive(pickerActiveIndex + 1);
      return;
    }
    if (e.key === "ArrowUp") {
      e.preventDefault();
      setPickerActive(pickerActiveIndex - 1);
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      closePicker();
      return;
    }
    if (e.key === "Enter" && pickerActiveIndex >= 0) {
      // Panel open with a highlight → select it; do NOT also trigger Add.
      e.preventDefault();
      const items = Array.from(appPickerPanel.children) as HTMLElement[];
      const proc = items[pickerActiveIndex].querySelector(".app-picker-item-proc");
      if (proc && proc.textContent) appRuleProcess.value = proc.textContent;
      closePicker();
      return;
    }
  }
  // Existing behavior: Enter (no highlighted item) triggers Add Rule.
  if (e.key === "Enter") appRuleAddBtn.click();
});

// Close on click-outside. A mousedown inside the panel is handled with preventDefault on
// items, so the input keeps focus and the selection lands before this fires.
document.addEventListener("mousedown", (e) => {
  const target = e.target as Node;
  if (!appPickerPanel.contains(target) && target !== appRuleProcess) {
    closePicker();
  }
});

// ---------------------------------------------------------------------------
// Custom selects — replaces every native <select> dropdown with a dark,
// app-themed panel that matches the app-picker. The native element is kept
// (display:none) as the source of truth so all existing change handlers keep
// working; the custom trigger/panel merely mirrors its value and fires
// `change` on selection.
// ---------------------------------------------------------------------------
let customSelectOpen = false;
function closeAllCustomSelects() {
  if (!customSelectOpen) return;
  customSelectOpen = false;
  document.querySelectorAll(".custom-select-panel").forEach((p) => p.classList.add("hidden"));
  document.querySelectorAll(".custom-select").forEach((w) => w.classList.remove("open"));
  document.querySelectorAll<HTMLButtonElement>(".custom-select-trigger").forEach((t) => t.setAttribute("aria-expanded", "false"));
}

function positionCustomPanel(trigger: HTMLElement, panel: HTMLElement) {
  const rect = trigger.getBoundingClientRect();
  const gap = 4;
  const maxH = 240;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  // Default below the trigger
  let top = rect.bottom + gap;
  let left = rect.left;
  const font = getComputedStyle(trigger).font;
  const measure = document.createElement("canvas").getContext("2d");
  if (measure) measure.font = font;
  const labelWidth = Math.max(0, ...Array.from(panel.children, option =>
    measure?.measureText(option.textContent || "").width || 0));
  const width = Math.min(vw - 16, Math.max(rect.width, labelWidth + 48));
  // Measure wrapping at the final width, not at a stale narrow-panel width.
  panel.style.width = width + "px";
  // Clamp width if it would overflow viewport
  if (left + width > vw - 8) left = Math.max(8, vw - width - 8);
  // Measure the panel's actual needed height. When hidden scrollHeight is 0, so we
  // temporarily reveal it off-screen to get a real measurement; otherwise we
  // overestimate at maxH, push the flipped panel to the top of the viewport
  // (the "dropdown at the top of the page" bug) and flip more aggressively
  // than needed.
  let neededH = panel.scrollHeight;
  if (panel.classList.contains("hidden") || neededH === 0) {
    const prevDisplay = panel.style.display;
    const prevVisibility = panel.style.visibility;
    panel.style.visibility = "hidden";
    panel.style.display = "flex";
    panel.classList.remove("hidden");
    neededH = panel.scrollHeight;
    panel.classList.add("hidden");
    panel.style.display = prevDisplay;
    panel.style.visibility = prevVisibility;
    if (!neededH) {
      const count = panel.children.length;
      neededH = Math.min(maxH, count * 32 + 8);
      if (!neededH) neededH = 140;
    }
  }
  neededH = Math.min(neededH, maxH);
  const spaceBelow = vh - rect.bottom - 8;
  const spaceAbove = rect.top - 8;
  const preferAbove = spaceBelow < neededH && spaceAbove > spaceBelow;
  if (preferAbove) {
    panel.style.maxHeight = Math.min(maxH, spaceAbove - gap) + "px";
    const h = Math.min(neededH, spaceAbove - gap);
    top = rect.top - h - gap;
    if (top < 8) top = 8;
  } else {
    panel.style.maxHeight = Math.min(maxH, spaceBelow - gap) + "px";
  }
  const snap = (value: number) => Math.round(value * devicePixelRatio) / devicePixelRatio;
  panel.style.left = snap(left) + "px";
  panel.style.top = snap(top) + "px";
  panel.style.width = snap(width) + "px";
}

function syncCustomSelectDisplay(select: HTMLSelectElement) {
  const wrapper = (select as unknown as { _customWrapper?: HTMLElement })._customWrapper;
  if (!wrapper) return;
  const trigger = wrapper.querySelector<HTMLButtonElement>(".custom-select-trigger");
  if (trigger) trigger.disabled = select.disabled;
  const valueSpan = wrapper.querySelector<HTMLElement>(".custom-select-value");
  if (!valueSpan) return;
  const opt = select.options[select.selectedIndex];
  valueSpan.textContent = opt ? (opt.textContent?.trim() ?? "") : "";
  // Update selected mark in panel if already rendered
  const panel = (select as unknown as { _customPanel?: HTMLElement })._customPanel;
  if (panel) {
    Array.from(panel.children).forEach((el) => {
      const v = (el as HTMLElement).dataset.value;
      el.classList.toggle("selected", v === select.value);
    });
  }
}

function enhanceSelect(select: HTMLSelectElement) {
  if (select.hasAttribute("data-static-model")) return;
  if ((select as unknown as { dataset: DOMStringMap }).dataset.customized) return;
  (select as unknown as { dataset: DOMStringMap }).dataset.customized = "true";
  const wrapper = document.createElement("div");
  wrapper.className = "custom-select";
  wrapper.dataset.selectId = select.id;
  // Insert wrapper where the select was, then move the select inside (hidden)
  select.parentNode!.insertBefore(wrapper, select);
  wrapper.appendChild(select);
  (select as unknown as { _customWrapper?: HTMLElement })._customWrapper = wrapper;
  select.style.display = "none";
  const trigger = document.createElement("button");
  trigger.type = "button";
  trigger.className = "custom-select-trigger";
  trigger.setAttribute("aria-haspopup", "listbox");
  trigger.setAttribute("aria-expanded", "false");
  const valueSpan = document.createElement("span");
  valueSpan.className = "custom-select-value";
  const chevron = document.createElement("span");
  chevron.className = "custom-select-chevron";
  chevron.setAttribute("aria-hidden", "true");
  chevron.innerHTML = `<svg width="10" height="6" viewBox="0 0 10 6" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M1 1l4 4 4-4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  trigger.append(valueSpan, chevron);
  wrapper.appendChild(trigger);
  const panel = document.createElement("div");
  panel.className = "custom-select-panel hidden";
  panel.setAttribute("role", "listbox");
  if (select.id) panel.setAttribute("aria-labelledby", select.id);
  document.body.appendChild(panel);
  (select as unknown as { _customPanel?: HTMLElement })._customPanel = panel;
  // Also keep refs on wrapper for positioning
  (wrapper as unknown as { _panel?: HTMLElement; _trigger?: HTMLElement })._panel = panel;
  (wrapper as unknown as { _panel?: HTMLElement; _trigger?: HTMLElement })._trigger = trigger;
  const renderOptions = () => {
    panel.innerHTML = "";
    Array.from(select.options).forEach((opt) => {
      const item = document.createElement("div");
      item.className = "custom-select-option";
      if (opt.value === select.value) item.classList.add("selected");
      item.textContent = opt.textContent?.trim() ?? "";
      item.dataset.value = opt.value;
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(opt.value === select.value));
      item.addEventListener("mousedown", (e) => {
        e.preventDefault();
        e.stopPropagation();
        if (opt.value !== select.value) {
          select.value = opt.value;
          select.dispatchEvent(new Event("change", { bubbles: true }));
        } else {
          syncCustomSelectDisplay(select);
        }
        closeAllCustomSelects();
        trigger.focus();
      });
      panel.appendChild(item);
    });
  };
  (select as unknown as { _customRender?: () => void })._customRender = renderOptions;
  const open = () => {
    closeAllCustomSelects();
    renderOptions();
    // highlight selected
    const selected = panel.querySelector<HTMLElement>(".selected");
    if (selected) selected.classList.add("active");
    positionCustomPanel(trigger, panel);
    panel.classList.remove("hidden");
    wrapper.classList.add("open");
    trigger.setAttribute("aria-expanded", "true");
    customSelectOpen = true;
    // ensure active is visible
    panel.querySelector<HTMLElement>(".active")?.scrollIntoView({ block: "nearest" });
  };
  const close = () => {
    panel.classList.add("hidden");
    wrapper.classList.remove("open");
    trigger.setAttribute("aria-expanded", "false");
    panel.querySelectorAll(".active").forEach((el) => el.classList.remove("active"));
    customSelectOpen = false;
  };
  trigger.addEventListener("click", (e) => {
    e.stopPropagation();
    if (panel.classList.contains("hidden")) open();
    else close();
  });
  trigger.addEventListener("keydown", (e) => {
    const options = Array.from(panel.children) as HTMLElement[];
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (panel.classList.contains("hidden")) {
        open();
        return;
      }
      let idx = options.findIndex((el) => el.classList.contains("active"));
      options.forEach((el) => el.classList.remove("active"));
      if (e.key === "ArrowDown") idx = idx < 0 ? 0 : (idx + 1) % options.length;
      else idx = idx < 0 ? options.length - 1 : (idx - 1 + options.length) % options.length;
      options[idx]?.classList.add("active");
      options[idx]?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter" || e.key === " ") {
      if (!panel.classList.contains("hidden")) {
        e.preventDefault();
        const active = panel.querySelector<HTMLElement>(".custom-select-option.active");
        const target = active ?? (panel.querySelector<HTMLElement>(".custom-select-option.selected"));
        if (target?.dataset.value !== undefined) {
          select.value = target.dataset.value;
          select.dispatchEvent(new Event("change", { bubbles: true }));
        }
        close();
      } else if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        open();
      }
    } else if (e.key === "Escape") {
      if (!panel.classList.contains("hidden")) {
        e.preventDefault();
        close();
      }
    } else if (e.key === "Home") {
      if (!panel.classList.contains("hidden")) {
        e.preventDefault();
        options.forEach((el) => el.classList.remove("active"));
        options[0]?.classList.add("active");
        options[0]?.scrollIntoView({ block: "nearest" });
      }
    } else if (e.key === "End") {
      if (!panel.classList.contains("hidden")) {
        e.preventDefault();
        options.forEach((el) => el.classList.remove("active"));
        options[options.length - 1]?.classList.add("active");
        options[options.length - 1]?.scrollIntoView({ block: "nearest" });
      }
    }
  });
  // Keep display in sync when value changes programmatically
  select.addEventListener("change", () => syncCustomSelectDisplay(select));
  // Observe dynamic option changes (microphone list)
  const observer = new MutationObserver(() => {
    renderOptions();
    syncCustomSelectDisplay(select);
  });
  observer.observe(select, { childList: true, subtree: true, attributes: true });
  renderOptions();
  syncCustomSelectDisplay(select);
}

function initCustomSelects() {
  document.querySelectorAll<HTMLSelectElement>("select").forEach((sel) => enhanceSelect(sel));
}

// Global close handlers for custom selects
document.addEventListener("mousedown", (e) => {
  const target = e.target as Node;
  const isInside = (target as HTMLElement).closest?.(".custom-select, .custom-select-panel");
  if (!isInside) closeAllCustomSelects();
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") closeAllCustomSelects();
});
window.addEventListener("resize", closeAllCustomSelects);
window.addEventListener("scroll", closeAllCustomSelects, { capture: true, passive: true });

// Give single-line control labels their own measurable text box. This keeps
// font leading out of flex centering and survives dynamic button text updates.
const labelButtons = ".btn-primary,.btn-secondary,.btn-danger,.toggle-btn,.preset-btn,.undo-toast-btn";
function centerButtonLabels(root: ParentNode = document) {
  const buttons = [...root.querySelectorAll<HTMLButtonElement>(labelButtons)];
  if (root instanceof HTMLButtonElement && root.matches(labelButtons)) buttons.push(root);
  for (const button of buttons) {
    for (const node of [...button.childNodes]) {
      if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) continue;
      const label = document.createElement("span");
      label.className = "button-label";
      label.textContent = node.textContent;
      node.replaceWith(label);
    }
  }
}
centerButtonLabels();
new MutationObserver(records => {
  for (const record of records) {
    if (record.target instanceof HTMLButtonElement) centerButtonLabels(record.target);
    for (const node of record.addedNodes) {
      if (!(node instanceof HTMLElement)) continue;
      if (!node.firstElementChild && !(node instanceof HTMLButtonElement)) continue;
      centerButtonLabels(node);
    }
  }
}).observe(document.body, { childList: true, subtree: true });

// Model rows (Download/Delete, Off/On). A 30px control is 37.5 device pixels
// at 125%, so a row that lands between device pixels (after a two-line hint,
// another engine's row, a resize) draws its buttons a pixel short with the
// label a pixel low. Shift each visible row by less than a pixel onto the
// device grid so every row renders like the others. Each control is snapped
// on its own: it is centred against a taller dropdown inside its row.
let snapQueued = false;
function snapModelRows() {
  snapQueued = false;
  const controls = [...document.querySelectorAll<HTMLElement>(".model-row > button, .model-row > .toggle-group")];
  for (const control of controls) { control.style.marginTop = ""; control.style.marginBottom = ""; }
  const ratio = window.devicePixelRatio || 1;
  const offsets = controls.map((control) => {
    const top = control.getBoundingClientRect().top * ratio;
    // Aim an eighth of a pixel past the grid line. Measured in WebView2 by
    // sweeping a control across one device pixel: at 125% a 30px button
    // draws its label centred (13/13) from 0 to 0.25 past the line and a
    // pixel low beyond that, and Off/On is stable from 0 to 0.4. Aiming at
    // the line itself sits on the edge, where 0.01px decides the result.
    return control.offsetParent ? (Math.round(top - 0.125) + 0.125 - top) / ratio : 0;
  });
  // Equal and opposite margins move the control without moving anything
  // else, and unlike position/transform they create no separately rounded
  // paint layer.
  controls.forEach((control, index) => {
    const shift = offsets[index];
    if (Math.abs(shift) < 0.0005) return;
    control.style.marginTop = `${shift.toFixed(4)}px`;
    control.style.marginBottom = `${(-shift).toFixed(4)}px`;
  });
}
function queueModelRowSnap() {
  if (snapQueued) return;
  snapQueued = true;
  requestAnimationFrame(snapModelRows);
}
const rowSnapObserver = new ResizeObserver(queueModelRowSnap);
// A control that is shown or hidden (Delete appears once a model is on disk)
// resizes itself, not necessarily its row, so watch the controls as well.
document.querySelectorAll<HTMLElement>(".model-row, .model-row > button, .model-row > .toggle-group").forEach((el) => {
  rowSnapObserver.observe(el);
  const list = el.closest<HTMLElement>(".settings-list");
  if (list) rowSnapObserver.observe(list);
});
window.addEventListener("resize", queueModelRowSnap);
window.addEventListener("scroll", queueModelRowSnap, { capture: true, passive: true });
void document.fonts?.ready.then(queueModelRowSnap);

// Initialise immediately (script is at end of body) and also on DOM ready for safety
initCustomSelects();
if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", initCustomSelects);
}

// ---------------------------------------------------------------------------
// In-app updates
//
// The updater compares this build's version against latest.json on the GitHub release and,
// if newer, downloads the signed NSIS installer and runs it in passive mode (a progress bar,
// no wizard to click through). Windows terminates the app as the installer takes over, so
// the relaunch below only matters if that ever stops being true.
//
// A failed check is deliberately quiet on startup — no network, a rate-limited GitHub, or a
// release without latest.json must never greet someone with an error they cannot act on.
// The same failure IS reported when the check was asked for by the button.
// ---------------------------------------------------------------------------
const updateBtn = document.getElementById("update-btn") as HTMLButtonElement;
const updateStatus = document.getElementById("update-status")!;
const appVersion = document.getElementById("app-version")!;
const updateProgress = document.getElementById("update-progress")!;
const updateProgressFill = document.getElementById("update-progress-fill")!;
const updateBanner = document.getElementById("update-banner")!;
const updateBannerText = document.getElementById("update-banner-text")!;
const updateBannerAction = document.getElementById("update-banner-action")!;
const updateBannerDismiss = document.getElementById("update-banner-dismiss")!;

/// The update found by the last check, held so the button can install it on the next click
/// without re-querying GitHub.
let pendingUpdate: Update | null = null;

/// Single shared in-flight check(). The startup check and a button click must never hit
/// GitHub concurrently: a click that lands while the startup check is still running joins
/// it, so both continuations see one answer and the panel never fights the banner.
let updateCheckInFlight: Promise<Update | null> | null = null;

function checkForUpdateOnce(): Promise<Update | null> {
  if (!updateCheckInFlight) {
    updateCheckInFlight = checkForUpdate().finally(() => {
      updateCheckInFlight = null;
    });
  }
  return updateCheckInFlight;
}

let updateInstalling = false;
async function installUpdate(update: Update) {
  if (updateInstalling) return;
  updateInstalling = true;
  updateBanner.classList.add("hidden");
  updateBtn.disabled = true;
  updateBtn.textContent = "Downloading…";
  updateProgress.classList.remove("hidden");
  updateProgressFill.style.width = "0%";

  // contentLength arrives on Started; Progress events carry only the size of each chunk, so
  // the total has to be accumulated here to show a percentage.
  let total = 0;
  let received = 0;
  try {
    await update.downloadAndInstall((event) => {
      switch (event.event) {
        case "Started":
          total = event.data.contentLength ?? 0;
          break;
        case "Progress":
          received += event.data.chunkLength;
          if (total > 0) {
            updateProgressFill.style.width = `${Math.min(100, (received / total) * 100)}%`;
          }
          break;
        case "Finished":
          updateProgressFill.style.width = "100%";
          updateStatus.textContent = "Installing… Onyx will restart.";
          break;
      }
    });
    await relaunch();
  } catch (e) {
    updateProgress.classList.add("hidden");
    updateStatus.textContent = `Update failed: ${String(e)}`;
    updateBtn.disabled = false;
    updateBtn.textContent = "Retry";
    updateInstalling = false;
  }
}

/// Shows the banner unless this exact version was already dismissed. The comparison is an
/// equality check, not an ordering one: dismissing 0.1.3 must not also silence 0.1.4, and a
/// release that is pulled and re-cut keeps its identity.
function updatesPanelVisible(): boolean {
  return !!document.getElementById("section-settings")?.classList.contains("active")
    && !!document.getElementById("section-general")?.classList.contains("active");
}

function showUpdateBanner(version: string) {
  if (updateInstalling || version === (currentSettings?.dismissedUpdateVersion || "")) return;
  // The Updates panel carries the same news as its status line and button; while the user
  // is looking at it the banner would be a duplicate prompt. This also covers a launch
  // check that lands after the user has already opened the panel.
  // "section-general" is a Settings tab and stays active while other pages are
  // shown, so the Settings page itself must be open too (it was missed, and the
  // banner never appeared).
  if (updatesPanelVisible()) return;
  updateBannerText.textContent = `Onyx ${version} is available.`;
  updateBanner.classList.remove("hidden");
}

/// Remembers the dismissal so restarts stay quiet. Settings are the store rather than
/// localStorage so this survives a webview data reset and is inspectable in settings.json.
updateBannerDismiss.addEventListener("click", () => {
  updateBanner.classList.add("hidden");
  if (!pendingUpdate || !currentSettings) return;
  currentSettings.dismissedUpdateVersion = pendingUpdate.version;
  saveSettings();
});

// Send the user to the Updates panel first, so the download progress is somewhere visible
// rather than happening behind a banner that has just vanished.
updateBannerAction.addEventListener("click", () => {
  updateBanner.classList.add("hidden");
  showPage("general");
  runUpdateCheck(true);
});

async function runUpdateCheck(userAsked: boolean) {
  if (pendingUpdate) {
    await installUpdate(pendingUpdate);
    return;
  }
  if (userAsked) {
    updateBtn.disabled = true;
    updateStatus.textContent = "Checking…";
    // A check asked for from the panel is answered in the panel: clear any banner so the
    // result shows as the button + status line only, never as a pop-up.
    updateBanner.classList.add("hidden");
  }
  try {
    const update = await checkForUpdateOnce();
    if (update) {
      pendingUpdate = update;
      updateStatus.textContent = `Version ${update.version} is available.`;
      updateBtn.textContent = "Download & install";
      updateBtn.disabled = false;
      // An explicit check always surfaces the update in the panel above; the banner is the
      // unprompted channel, so only it honours a past dismissal.
      if (!userAsked) showUpdateBanner(update.version);
    } else if (userAsked) {
      updateStatus.textContent = "You're on the latest version.";
      updateBtn.disabled = false;
    }
  } catch (e) {
    if (userAsked) {
      updateStatus.textContent = `Could not check for updates: ${String(e)}`;
      updateBtn.disabled = false;
    } else {
      console.warn("Background update check failed:", e);
    }
  }
}

updateBtn.addEventListener("click", () => runUpdateCheck(true));

// Onyx usually lives in the tray for days, so a check at launch alone can miss a
// release for a long time. Check again when the window is brought up, at most
// every few hours; an update already found is simply shown again.
const UPDATE_RECHECK_MS = 4 * 60 * 60 * 1000;
let lastUpdateCheckAt = 0;
function recheckForUpdateOnShow() {
  if (document.visibilityState !== "visible" || !currentSettings) return;
  if (pendingUpdate) { showUpdateBanner(pendingUpdate.version); return; }
  if (Date.now() - lastUpdateCheckAt < UPDATE_RECHECK_MS) return;
  lastUpdateCheckAt = Date.now();
  void runUpdateCheck(false);
}
document.addEventListener("visibilitychange", recheckForUpdateOnShow);
window.addEventListener("focus", recheckForUpdateOnShow);

// Initialize
getVersion()
  .then((v) => {
    appVersion.textContent = v;
  })
  .catch(() => {});

let windowShown = false;
async function revealWindow() {
  if (windowShown) return;
  windowShown = true;
  await initialHistoryFrame;
  await waitForMaterial();
  await document.fonts?.ready;
  await waitForMaterial();
  // Release only the startup cover, before the two frames used for reveal.
  // Normal opening, focus and maximize/restore never touch this attribute.
  document.documentElement.dataset.uiReady = "true";
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      invoke("show_main_window").catch(() => {});
    });
  });
}

// Begin the ready-frame reveal after settings, or start waiting at 600ms.
// The native 1500ms safety valve remains available if frontend setup fails.
const revealTimer = setTimeout(revealWindow, 600);

// The startup check runs only once settings are in hand — the banner has to know which
// version was already dismissed, and currentSettings is unset until the load resolves.
initDictionaryFeature({ settings: () => currentSettings, save: saveSettings, toast: showToast, reload: loadDictionary });

loadSettings().finally(() => {
  clearTimeout(revealTimer);
  revealWindow();
  lastUpdateCheckAt = Date.now();
  runUpdateCheck(false);
});
