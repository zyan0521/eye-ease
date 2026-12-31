export type ReminderMode = "toast" | "modal" | "overlay";
export type ThemeMode = "light" | "dark";
export type BreakKind = "eye" | "rest";

export interface TrackConfig {
  enabled: boolean;
  intervalMinutes: number;
  durationSeconds: number;
  mode: ReminderMode;
}

export interface AppConfig {
  eye: TrackConfig;
  rest: TrackConfig;
  pauseOnFullscreen: boolean;
  idleResetEnabled: boolean;
  idleResetMinutes: number;
  autostart: boolean;
  theme: ThemeMode;
}

export interface ReminderEvent {
  kind: BreakKind;
  mode: ReminderMode;
  durationSeconds: number;
}

export interface SchedulerSnapshot {
  eyeRemainingSeconds: number;
  restRemainingSeconds: number;
  eyeEnabled: boolean;
  restEnabled: boolean;
  tempPausedRemainingSeconds: number;
  pausedByFullscreen: boolean;
  activeReminder: ReminderEvent | null;
}

export interface FullStatePayload {
  config: AppConfig;
  snapshot: SchedulerSnapshot;
}

export const MODE_LABELS: Record<ReminderMode, string> = {
  toast: "角落轻浮窗",
  modal: "居中弹窗",
  overlay: "全屏遮罩",
};

export interface FluentPalette {
  mica: string;
  card: string;
  controlFill: string;
  subtleFill: string;
  border: string;
  strongBorder: string;
  text: string;
  textSec: string;
  accent: string;
  accentText: string;
  accentSoft: string;
  toggleOffBorder: string;
  toggleOffKnob: string;
  acrylic: string;
  overlay: string;
}

export const FLUENT_PALETTES: Record<ThemeMode, FluentPalette> = {
  light: {
    mica: "rgba(243, 243, 243, 0.94)",
    card: "#FBFBFB",
    controlFill: "#FFFFFF",
    subtleFill: "rgba(0, 0, 0, 0.04)",
    border: "rgba(0, 0, 0, 0.075)",
    strongBorder: "rgba(0, 0, 0, 0.14)",
    text: "#1A1A1A",
    textSec: "#5D5D5D",
    accent: "#0067C0",
    accentText: "#FFFFFF",
    accentSoft: "rgba(0, 103, 192, 0.09)",
    toggleOffBorder: "#8A8A8A",
    toggleOffKnob: "#5D5D5D",
    acrylic: "rgba(249, 249, 249, 0.95)",
    overlay: "rgba(243, 243, 243, 0.94)",
  },
  dark: {
    mica: "rgba(32, 32, 32, 0.95)",
    card: "#2B2B2B",
    controlFill: "#333333",
    subtleFill: "rgba(255, 255, 255, 0.06)",
    border: "rgba(255, 255, 255, 0.08)",
    strongBorder: "rgba(255, 255, 255, 0.16)",
    text: "#FFFFFF",
    textSec: "#C2C2C2",
    accent: "#60CDFF",
    accentText: "#000000",
    accentSoft: "rgba(96, 205, 255, 0.14)",
    toggleOffBorder: "#9A9A9A",
    toggleOffKnob: "#CECECE",
    acrylic: "rgba(44, 44, 44, 0.96)",
    overlay: "rgba(22, 22, 22, 0.94)",
  },
};

export function formatMmSs(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${String(m).padStart(2, "0")}:${String(rem).padStart(2, "0")}`;
}
