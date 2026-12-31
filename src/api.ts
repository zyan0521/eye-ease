import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AppConfig, BreakKind, FullStatePayload } from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const DEFAULT_CONFIG: AppConfig = {
  eye: { enabled: true, intervalMinutes: 20, durationSeconds: 20, mode: "toast" },
  rest: { enabled: true, intervalMinutes: 60, durationSeconds: 180, mode: "modal" },
  pauseOnFullscreen: true,
  idleResetEnabled: true,
  idleResetMinutes: 3,
  autostart: false,
  theme: "light",
};

// Local browser fallback state so the UI can also be previewed & tested directly in Vite
let mockConfig: AppConfig = structuredClone(DEFAULT_CONFIG);
let mockEyeRem = mockConfig.eye.intervalMinutes * 60;
let mockRestRem = mockConfig.rest.intervalMinutes * 60;

export async function fetchState(): Promise<FullStatePayload> {
  if (isTauriRuntime()) {
    return invoke<FullStatePayload>("get_state");
  }
  return {
    config: structuredClone(mockConfig),
    snapshot: {
      eyeRemainingSeconds: mockConfig.eye.enabled ? mockEyeRem : 0,
      restRemainingSeconds: mockConfig.rest.enabled ? mockRestRem : 0,
      eyeEnabled: mockConfig.eye.enabled,
      restEnabled: mockConfig.rest.enabled,
      tempPausedRemainingSeconds: 0,
      pausedByFullscreen: false,
      activeReminder: null,
    },
  };
}

export async function saveConfig(newConfig: AppConfig): Promise<FullStatePayload> {
  if (isTauriRuntime()) {
    return invoke<FullStatePayload>("update_config", { newConfig });
  }
  if (!newConfig.eye.enabled) {
    mockEyeRem = 0;
  } else if (!mockConfig.eye.enabled || mockConfig.eye.intervalMinutes !== newConfig.eye.intervalMinutes) {
    mockEyeRem = newConfig.eye.intervalMinutes * 60;
  }
  if (!newConfig.rest.enabled) {
    mockRestRem = 0;
  } else if (!mockConfig.rest.enabled || mockConfig.rest.intervalMinutes !== newConfig.rest.intervalMinutes) {
    mockRestRem = newConfig.rest.intervalMinutes * 60;
  }
  mockConfig = structuredClone(newConfig);
  return fetchState();
}

export async function triggerPreviewReminder(kind: BreakKind): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("preview_reminder", { kind });
  }
}

export async function dismissActiveReminder(kind: BreakKind): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("dismiss_reminder", { kind });
  }
}

export async function minimizeMainWindow(): Promise<void> {
  if (isTauriRuntime()) {
    await getCurrentWindow().minimize();
  }
}

export async function closeMainWindowToTray(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("close_main_window");
  }
}

export async function subscribeState(
  cb: (payload: FullStatePayload) => void
): Promise<UnlistenFn> {
  if (isTauriRuntime()) {
    return listen<FullStatePayload>("state-updated", (ev) => cb(ev.payload));
  }
  const id = window.setInterval(async () => {
    if (mockConfig.eye.enabled && mockEyeRem > 0) mockEyeRem--;
    if (mockConfig.rest.enabled && mockRestRem > 0) mockRestRem--;
    cb(await fetchState());
  }, 1000);
  return () => window.clearInterval(id);
}
