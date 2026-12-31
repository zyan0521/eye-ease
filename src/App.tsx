import React, { useEffect, useState } from "react";
import {
  dismissActiveReminder,
  fetchState,
  isTauriRuntime,
  saveConfig,
  subscribeState,
  triggerPreviewReminder,
} from "./api";
import { TitleBar } from "./components/TitleBar";
import {
  FLUENT_PALETTES,
  type AppConfig,
  type BreakKind,
  type FullStatePayload,
  type ReminderEvent,
  type ReminderMode,
} from "./types";
import { HomeView } from "./views/HomeView";
import { ReminderView } from "./views/ReminderView";
import { SettingsView } from "./views/SettingsView";

function parseHashRoute() {
  const hash = window.location.hash || "#/main?page=home";
  const [pathPart, queryPart] = hash.replace(/^#/, "").split("?");
  const params = new URLSearchParams(queryPart || "");
  return { path: pathPart || "/main", params };
}

export const App: React.FC = () => {
  const [route, setRoute] = useState(parseHashRoute);
  const [state, setState] = useState<FullStatePayload | null>(null);
  const [page, setPage] = useState<"home" | "settings">(
    route.params.get("page") === "settings" ? "settings" : "home"
  );
  // In standalone browser preview mode, render preview reminders inline
  const [browserPreview, setBrowserPreview] = useState<ReminderEvent | null>(null);

  useEffect(() => {
    const onHash = () => {
      const next = parseHashRoute();
      setRoute(next);
      if (next.path === "/main") {
        setPage(next.params.get("page") === "settings" ? "settings" : "home");
      }
    };
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void fetchState().then(setState);
    void subscribeState(setState).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (state) {
      document.documentElement.style.colorScheme = state.config.theme;
    }
  }, [state?.config.theme]);

  if (!state) return null;

  const palette = FLUENT_PALETTES[state.config.theme];

  // Dedicated Tauri Reminder Window Route
  if (route.path === "/reminder") {
    const kind = (route.params.get("kind") === "rest" ? "rest" : "eye") as BreakKind;
    const mode = (route.params.get("mode") || "toast") as ReminderMode;
    const duration = Math.max(5, Number(route.params.get("duration")) || 20);
    return (
      <ReminderView
        kind={kind}
        mode={mode}
        durationSeconds={duration}
        palette={palette}
        onDismiss={() => void dismissActiveReminder(kind)}
      />
    );
  }

  const handleUpdateConfig = async (next: AppConfig) => {
    const updated = await saveConfig(next);
    setState(updated);
  };

  const handlePreview = async (kind: BreakKind) => {
    if (isTauriRuntime()) {
      await triggerPreviewReminder(kind);
    } else {
      const track = state.config[kind];
      setBrowserPreview({
        kind,
        mode: track.mode,
        durationSeconds: track.durationSeconds,
      });
    }
  };

  const inTauri = isTauriRuntime();

  return (
    <div
      className={
        inTauri
          ? "w-full h-full flex flex-col overflow-hidden"
          : "w-full h-full min-h-screen flex items-center justify-center p-6"
      }
      style={
        inTauri
          ? { backgroundColor: palette.mica, color: palette.text }
          : {
              background:
                state.config.theme === "dark"
                  ? "linear-gradient(135deg, #0D1B2A 0%, #111824 50%, #0A1018 100%)"
                  : "linear-gradient(135deg, #D6E4F5 0%, #E7EEF8 48%, #DDE6F0 100%)",
            }
      }
    >
      <div
        className={
          inTauri
            ? "w-full h-full flex flex-col"
            : "relative w-full max-w-[540px] rounded-[8px] overflow-hidden flex flex-col"
        }
        style={{
          backgroundColor: palette.mica,
          color: palette.text,
          border: inTauri ? "none" : `1px solid ${palette.border}`,
          boxShadow: inTauri
            ? "none"
            : "0 24px 54px -12px rgba(0, 0, 0, 0.22), 0 2px 6px rgba(0, 0, 0, 0.06)",
        }}
      >
        <TitleBar
          showBack={page === "settings"}
          onBack={() => setPage("home")}
          palette={palette}
        />

        <main className="px-6 pb-6 pt-2 flex-1 overflow-hidden">
          {page === "home" ? (
            <HomeView
              config={state.config}
              snapshot={state.snapshot}
              palette={palette}
              onUpdateConfig={(c) => void handleUpdateConfig(c)}
              onOpenSettings={() => setPage("settings")}
            />
          ) : (
            <SettingsView
              config={state.config}
              palette={palette}
              onUpdateConfig={(c) => void handleUpdateConfig(c)}
              onPreview={(k) => void handlePreview(k)}
            />
          )}
        </main>
      </div>

      {/* Standalone browser preview modal/toast/overlay */}
      {!inTauri && browserPreview && (
        <div
          className={
            browserPreview.mode === "toast"
              ? "fixed bottom-5 right-5 z-50 w-[340px]"
              : "fixed inset-0 z-50"
          }
          style={
            browserPreview.mode === "modal"
              ? { backgroundColor: "rgba(0,0,0,0.32)" }
              : undefined
          }
        >
          <ReminderView
            kind={browserPreview.kind}
            mode={browserPreview.mode}
            durationSeconds={browserPreview.durationSeconds}
            palette={palette}
            onDismiss={() => setBrowserPreview(null)}
          />
        </div>
      )}
    </div>
  );
};
