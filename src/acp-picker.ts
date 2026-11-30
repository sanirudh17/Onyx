// Agent / model / effort picker for AI cleanup through local coding agents (ACP).
// Effort levels come from the agent for the selected model, so the slider's
// stops change with the model instead of being a fixed list.
import { invoke } from "@tauri-apps/api/core";
// Official agent icons from the ACP Registry (cdn.agentclientprotocol.com),
// bundled so the picker never fetches anything at runtime.
import claudeIcon from "./assets/agents/claude.svg?raw";
import codexIcon from "./assets/agents/codex.svg?raw";
import opencodeIcon from "./assets/agents/opencode.svg?raw";
import antigravityIcon from "./assets/agents/antigravity.svg?raw";
import piIcon from "./assets/agents/pi.svg?raw";
import grokIcon from "./assets/agents/grok.svg?raw";

interface AgentStatus { id: string; label: string; installed: boolean; running: boolean; installHint: string }
interface Choice { id: string; name: string; description: string }
interface Catalog { agent: string; models: Choice[]; currentModel: string; efforts: Choice[]; currentEffort: string }

export interface AcpSettings {
  aiProvider: string;
  acpAgent: string;
  acpModel: string;
  acpEffort: string;
  acpFavorites: string[];
}

const ICONS: Record<string, string> = { claude: claudeIcon, codex: codexIcon, opencode: opencodeIcon, antigravity: antigravityIcon, pi: piIcon, grok: grokIcon };
const STAR = '<svg viewBox="0 0 16 16" aria-hidden="true"><path fill="currentColor" d="M8 1.2l2.1 4.3 4.7.7-3.4 3.3.8 4.7L8 12l-4.2 2.2.8-4.7L1.2 6.2l4.7-.7z"/></svg>';
/// Fill `el` with the agent's icon (trusted, bundled SVG markup).
function setIcon(el: HTMLElement, agent: string) {
  el.innerHTML = ICONS[agent] ?? "";
  const svg = el.querySelector("svg");
  svg?.setAttribute("aria-hidden", "true");
  svg?.removeAttribute("width");
  svg?.removeAttribute("height");
}
const EFFORT_TONE: Record<string, string> = { none: "calm", minimal: "calm", low: "calm", default: "mid", medium: "mid", high: "warm", xhigh: "hot", max: "hot" };
const FAVORITES = "__favorites";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

export interface PickerOptions {
  /// Element id prefix of the trigger button, its text/icon spans and status line.
  prefix?: string;
  /// Map the picker's fields onto other settings keys (e.g. Prompt Mode's own model).
  keys?: Partial<Record<"aiProvider" | "acpAgent" | "acpModel" | "acpEffort", string>>;
}

/// The shared panel markup is cloned for every additional picker instance.
function panelFor(prefix: string): HTMLElement {
  const base = $("acp-panel");
  if (prefix === "acp") return base;
  const clone = base.cloneNode(true) as HTMLElement;
  clone.id = `${prefix}-panel`;
  clone.querySelectorAll("[id]").forEach((el) => el.removeAttribute("id"));
  clone.classList.add("hidden");
  document.body.appendChild(clone);
  return clone;
}

export function initAcpPicker(rawSettings: () => AcpSettings, save: () => Promise<void> | void, options: PickerOptions = {}) {
  const prefix = options.prefix ?? "acp";
  const keys = options.keys ?? {};
  // Read/write this instance's fields through the key map; favorites are shared.
  const settings = (): AcpSettings => new Proxy(rawSettings() as unknown as Record<string, unknown>, {
    get: (target, key: string) => target[(keys as Record<string, string>)[key] ?? key],
    set: (target, key: string, value) => { target[(keys as Record<string, string>)[key] ?? key] = value; return true; },
  }) as unknown as AcpSettings;
  const trigger = $<HTMLButtonElement>(`${prefix}-trigger`);
  const triggerText = $(`${prefix}-trigger-text`);
  const triggerBadge = $(`${prefix}-trigger-badge`);
  const status = $(`${prefix}-status`);
  const panel = panelFor(prefix);
  const part = <T extends HTMLElement>(role: string) => panel.querySelector(`[data-role="${role}"]`) as T;
  const tabs = part("tabs");
  const search = part<HTMLInputElement>("search");
  const list = part("list");
  const effortBox = part("effort");
  const effortLabel = part("effort-label");
  const effortRange = part<HTMLInputElement>("effort-range");
  const effortDots = part("slider-dots");
  const effortReset = part<HTMLButtonElement>("effort-reset");

  let agents: AgentStatus[] = [];
  const catalogs = new Map<string, Catalog>();
  const loading = new Map<string, Promise<Catalog | null>>();
  const errors = new Map<string, string>();
  // Settings load asynchronously after this module initializes; read them lazily.
  let tab = "claude";

  const agentLabel = (id: string) => agents.find((a) => a.id === id)?.label ?? id;
  const modelName = (agent: string, model: string) =>
    catalogs.get(agent)?.models.find((m) => m.id === model)?.name ?? model;

  function renderTrigger() {
    const s = settings();
    const catalog = catalogs.get(s.acpAgent);
    const model = s.acpModel || catalog?.currentModel || "";
    const effort = catalog?.efforts.find((e) => e.id === s.acpEffort)?.name ?? (catalog && !catalog.efforts.length ? "" : s.acpEffort);
    setIcon(triggerBadge, s.acpAgent);
    triggerBadge.dataset.agent = s.acpAgent;
    triggerText.textContent = [agentLabel(s.acpAgent), model ? modelName(s.acpAgent, model) : "Default model", effort ? capitalize(effort) : ""]
      .filter(Boolean).join(" · ");
  }

  function setStatus(text: string, tone: "" | "warn" = "") {
    status.textContent = text;
    status.classList.toggle("warn", tone === "warn");
  }

  async function loadAgents() {
    try { agents = await invoke<AgentStatus[]>("acp_agents"); } catch { agents = []; }
    renderTabs();
    renderTrigger();
    const current = agents.find((a) => a.id === settings().acpAgent);
    if (current && !current.installed) setStatus(`${current.label} isn't installed. ${current.installHint}`, "warn");
  }

  function loadCatalog(agent: string, model = "", force = false): Promise<Catalog | null> {
    if (!force && catalogs.has(agent) && !model) return Promise.resolve(catalogs.get(agent)!);
    const key = `${agent}::${model}`;
    if (loading.has(key)) return loading.get(key)!;
    errors.delete(agent);
    const effort = settings().acpEffort || "low";
    const job = invoke<Catalog>("acp_catalog", { agent, model, effort })
      .then((catalog) => { catalogs.set(agent, catalog); return catalog; })
      .catch((error) => { errors.set(agent, String(error)); return null; })
      .finally(() => { loading.delete(key); if (!panel.classList.contains("hidden")) render(); renderTrigger(); });
    loading.set(key, job);
    if (!panel.classList.contains("hidden")) render();
    return job;
  }

  function renderTabs() {
    tabs.replaceChildren();
    const make = (id: string, label: string, dim = false) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "acp-tab" + (tab === id ? " active" : "") + (dim ? " dim" : "");
      b.setAttribute("role", "tab");
      b.setAttribute("aria-selected", String(tab === id));
      b.title = label;
      b.setAttribute("aria-label", label);
      b.dataset.agent = id;
      if (id === FAVORITES) b.innerHTML = STAR; else setIcon(b, id);
      b.addEventListener("click", () => selectTab(id));
      tabs.appendChild(b);
    };
    make(FAVORITES, "Favorites");
    for (const a of agents) make(a.id, a.installed ? a.label : `${a.label} (not installed)`, !a.installed);
  }

  function selectTab(id: string) {
    tab = id;
    renderTabs();
    render();
    const agent = agents.find((a) => a.id === id);
    if (agent?.installed) {
      const model = id === settings().acpAgent ? settings().acpModel : "";
      void loadCatalog(id, model);
    }
  }

  function rows(): { agent: string; model: Choice }[] {
    const q = search.value.trim().toLowerCase();
    const match = (c: Choice) => !q || c.name.toLowerCase().includes(q) || c.id.toLowerCase().includes(q);
    if (tab === FAVORITES) {
      return settings().acpFavorites.map((key) => {
        const [agent, ...rest] = key.split("::");
        const id = rest.join("::");
        return { agent, model: catalogs.get(agent)?.models.find((m) => m.id === id) ?? { id, name: id, description: "" } };
      }).filter((r) => match(r.model) || agentLabel(r.agent).toLowerCase().includes(q));
    }
    return (catalogs.get(tab)?.models ?? []).filter(match).map((model) => ({ agent: tab, model }));
  }

  function note(text: string) {
    const p = document.createElement("p");
    p.className = "acp-note";
    p.textContent = text;
    list.appendChild(p);
  }

  function render() {
    list.replaceChildren();
    const s = settings();
    const agent = agents.find((a) => a.id === tab);
    if (tab !== FAVORITES) {
      if (agent && !agent.installed) { note(`${agent.label} isn't installed on this PC. ${agent.installHint}`); renderEffort(); return; }
      if (errors.has(tab)) { note(errors.get(tab)!); renderEffort(); return; }
      if (!catalogs.has(tab)) { note(`Starting ${agentLabel(tab)}… the first start can take a moment.`); renderEffort(); return; }
    }
    const items = rows();
    if (!items.length) note(tab === FAVORITES ? "Star a model to keep it here." : "No models match.");
    for (const { agent: a, model } of items) {
      const selected = a === s.acpAgent && model.id === (s.acpModel || catalogs.get(a)?.currentModel);
      const row = document.createElement("div");
      row.className = "acp-row" + (selected ? " active" : "");
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", String(selected));
      row.tabIndex = 0;
      row.title = model.description || model.id;
      const name = document.createElement("span");
      name.className = "acp-row-name";
      name.textContent = model.name;
      if (tab === FAVORITES) {
        const badge = document.createElement("span");
        badge.className = "acp-badge small";
        badge.dataset.agent = a;
        setIcon(badge, a);
        row.appendChild(badge);
      }
      row.appendChild(name);
      const key = `${a}::${model.id}`;
      const fav = s.acpFavorites.includes(key);
      const star = document.createElement("button");
      star.type = "button";
      star.className = "acp-star" + (fav ? " on" : "");
      star.setAttribute("aria-label", fav ? `Unstar ${model.name}` : `Star ${model.name}`);
      star.setAttribute("aria-pressed", String(fav));
      star.textContent = fav ? "★" : "☆";
      star.addEventListener("click", (e) => {
        e.stopPropagation();
        const favs = settings().acpFavorites;
        const i = favs.indexOf(key);
        if (i >= 0) favs.splice(i, 1); else favs.push(key);
        void save();
        render();
      });
      row.appendChild(star);
      const choose = () => void chooseModel(a, model.id);
      row.addEventListener("click", choose);
      row.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); choose(); } });
      list.appendChild(row);
    }
    renderEffort();
  }

  async function chooseModel(agent: string, model: string) {
    const s = settings();
    s.acpAgent = agent;
    s.acpModel = model;
    void save();
    render();
    renderTrigger();
    setStatus(`Applying ${modelName(agent, model)}…`);
    const catalog = await loadCatalog(agent, model, true);
    if (catalog) {
      // The backend applied the nearest supported level; keep what is in effect.
      if (catalog.efforts.length && catalog.currentEffort) s.acpEffort = catalog.currentEffort;
      void save();
      setStatus(catalog.efforts.length ? "" : "This model has no effort setting.");
    } else setStatus(errors.get(agent) ?? "The agent didn't respond.", "warn");
    renderTrigger();
    render();
  }

  function renderEffort() {
    const s = settings();
    const showFor = tab === FAVORITES ? s.acpAgent : tab;
    const catalog = catalogs.get(showFor);
    const efforts = showFor === s.acpAgent ? catalog?.efforts ?? [] : [];
    effortBox.classList.toggle("hidden", efforts.length === 0);
    if (!efforts.length) return;
    let index = efforts.findIndex((e) => e.id === s.acpEffort);
    if (index < 0) index = Math.max(0, efforts.findIndex((e) => e.id === catalog!.currentEffort));
    effortRange.max = String(efforts.length - 1);
    effortRange.value = String(index);
    effortRange.style.setProperty("--fill", efforts.length > 1 ? `${(index / (efforts.length - 1)) * 100}%` : "0%");
    effortRange.setAttribute("aria-valuetext", efforts[index].name);
    effortLabel.textContent = capitalize(efforts[index].name);
    effortLabel.dataset.tone = EFFORT_TONE[efforts[index].id] ?? "mid";
    effortDots.replaceChildren(...efforts.map(() => document.createElement("span")));
  }

  effortRange.addEventListener("input", () => {
    const s = settings();
    const efforts = catalogs.get(s.acpAgent)?.efforts ?? [];
    const level = efforts[Number(effortRange.value)];
    if (!level) return;
    s.acpEffort = level.id;
    renderEffort();
    renderTrigger();
  });
  effortRange.addEventListener("change", () => void save());
  effortReset.addEventListener("click", () => {
    const s = settings();
    const efforts = catalogs.get(s.acpAgent)?.efforts ?? [];
    s.acpEffort = efforts.find((e) => e.id === "low")?.id ?? efforts[0]?.id ?? "low";
    renderEffort();
    renderTrigger();
    void save();
  });

  search.addEventListener("input", render);

  function position() {
    const r = trigger.getBoundingClientRect();
    const width = Math.max(340, r.width);
    const left = Math.min(window.innerWidth - width - 12, Math.max(12, r.right - width));
    const below = window.innerHeight - r.bottom - 18;
    const above = r.top - 18;
    panel.style.width = `${width}px`;
    panel.style.left = `${left}px`;
    // Always fit inside the window so the effort footer stays visible.
    const wanted = 460;
    const downward = below >= Math.min(wanted, 320) || below >= above;
    panel.style.maxHeight = `${Math.max(220, Math.min(wanted, downward ? below : above))}px`;
    if (downward) { panel.style.top = `${r.bottom + 6}px`; panel.style.bottom = ""; }
    else { panel.style.bottom = `${window.innerHeight - r.top + 6}px`; panel.style.top = ""; }
  }

  function open() {
    tab = settings().acpAgent || tab;
    panel.classList.remove("hidden");
    trigger.setAttribute("aria-expanded", "true");
    search.value = "";
    renderTabs();
    render();
    position();
    search.focus();
    void loadAgents().then(() => selectTab(tab)).then(position);
  }
  function close() {
    if (panel.classList.contains("hidden")) return;
    panel.classList.add("hidden");
    trigger.setAttribute("aria-expanded", "false");
  }
  trigger.addEventListener("click", () => (panel.classList.contains("hidden") ? open() : close()));
  document.addEventListener("mousedown", (e) => {
    const t = e.target as Node;
    if (!panel.contains(t) && !trigger.contains(t)) close();
  });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !panel.classList.contains("hidden")) { close(); trigger.focus(); } });
  window.addEventListener("resize", close);

  return {
    /// Called after settings load or the provider changes.
    refresh() {
      renderTrigger();
      if (settings().aiProvider === "acp") {
        void loadAgents().then(() => {
          const s = settings();
          if (agents.find((a) => a.id === s.acpAgent)?.installed) void loadCatalog(s.acpAgent, s.acpModel);
        });
      }
    },
  };
}

function capitalize(text: string) {
  return text ? text[0].toUpperCase() + text.slice(1) : text;
}
