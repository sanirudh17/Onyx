import { invoke } from "@tauri-apps/api/core";

let revision = 0;
let requested: string | null = null;
let settled: Promise<void> = Promise.resolve();

/** Follow the latest request if the user changes appearance during startup. */
export async function waitForMaterial(): Promise<void> {
  let pending: Promise<void>;
  do { pending = settled; await pending; } while (pending !== settled);
}

/** Serialize native appearance requests and coalesce rapid theme changes.
 * Settings persistence is deliberately not another material writer. */
export function syncMaterial(theme: string, light: boolean, acrylic = true): Promise<void> {
  const key = `${theme}:${light}:${acrylic}`;
  if (requested === key) return settled;
  requested = key;
  const current = ++revision;
  settled = settled.then(async () => {
    if (current !== revision) return;
    try {
      const accepted = await invoke<boolean>("window_material", { theme, light, acrylic });
      if (current === revision) {
        document.documentElement.dataset.material = accepted ? "glass" : "opaque";
      }
    } catch {
      if (current === revision) {
        requested = null;
        document.documentElement.dataset.material = "opaque";
      }
    }
  });
  return settled;
}
