import React, { useState } from "react";
import { Moon, Settings, SlidersHorizontal, Sun } from "lucide-react";
import { WinToggle } from "../components/WinToggle";
import {
  formatMmSs,
  MODE_LABELS,
  type AppConfig,
  type BreakKind,
  type FluentPalette,
  type SchedulerSnapshot,
} from "../types";

interface HomeViewProps {
  config: AppConfig;
  snapshot: SchedulerSnapshot;
  palette: FluentPalette;
  onUpdateConfig: (next: AppConfig) => void;
  onOpenSettings: () => void;
}

export const HomeView: React.FC<HomeViewProps> = ({
  config,
  snapshot,
  palette,
  onUpdateConfig,
  onOpenSettings,
}) => {
  const [editing, setEditing] = useState<BreakKind | null>(null);
  const [draftInterval, setDraftInterval] = useState<number>(20);
  const [draftDuration, setDraftDuration] = useState<number>(20);

  const isDark = config.theme === "dark";

  const toggleTheme = () => {
    onUpdateConfig({
      ...config,
      theme: isDark ? "light" : "dark",
    });
  };

  const toggleTrack = (kind: BreakKind) => {
    onUpdateConfig({
      ...config,
      [kind]: {
        ...config[kind],
        enabled: !config[kind].enabled,
      },
    });
  };

  const openEditor = (kind: BreakKind) => {
    const track = config[kind];
    setDraftInterval(track.intervalMinutes);
    setDraftDuration(kind === "eye" ? track.durationSeconds : Math.max(1, Math.round(track.durationSeconds / 60)));
    setEditing(kind);
  };

  const saveEditor = (kind: BreakKind) => {
    const iv = Math.max(1, Math.min(240, Math.round(draftInterval) || 1));
    const durSec =
      kind === "eye"
        ? Math.max(5, Math.min(3600, Math.round(draftDuration) || 20))
        : Math.max(1, Math.min(60, Math.round(draftDuration) || 3)) * 60;

    onUpdateConfig({
      ...config,
      [kind]: {
        ...config[kind],
        intervalMinutes: iv,
        durationSeconds: durSec,
      },
    });
    setEditing(null);
  };

  const renderCard = (
    kind: BreakKind,
    title: string,
    presets: number[],
    remainingSecs: number
  ) => {
    const track = config[kind];
    const isEditing = editing === kind;
    const durDisplay =
      kind === "eye"
        ? `${track.durationSeconds}s`
        : `${Math.max(1, Math.round(track.durationSeconds / 60))}m`;
    const durUnitZh = kind === "eye" ? "秒" : "分钟";

    const isTempPaused = snapshot.tempPausedRemainingSeconds > 0;
    const statusSub = !track.enabled
      ? "打开开关即开始计时"
      : isTempPaused
        ? "临时免打扰中"
        : snapshot.pausedByFullscreen
          ? "全屏自动暂停中"
          : MODE_LABELS[track.mode];

    return (
      <section
        key={kind}
        className="relative rounded-[8px] p-5 flex flex-col justify-between gap-4 transition-opacity duration-200"
        style={{
          backgroundColor: palette.card,
          border: `1px solid ${palette.border}`,
          opacity: track.enabled && !isTempPaused ? 1 : 0.64,
        }}
      >
        {/* Row 1: Title + Win11 ToggleSwitch */}
        <div className="flex items-center justify-between">
          <h3 className="text-[15px] font-semibold tracking-tight">{title}</h3>
          <WinToggle
            checked={track.enabled}
            onChange={() => toggleTrack(kind)}
            ariaLabel={`开启${title}提醒`}
            palette={palette}
          />
        </div>

        {/* Row 2: Live Countdown */}
        <div className="py-2">
          <div
            className="text-[36px] leading-none font-semibold tabular tracking-tight"
            style={{ color: track.enabled ? palette.text : palette.textSec }}
          >
            {track.enabled ? formatMmSs(remainingSecs) : "已关闭"}
          </div>
          <div className="text-[12px] mt-2" style={{ color: palette.textSec }}>
            {statusSub}
          </div>
        </div>

        {/* Row 3: Sleek Schedule Summary or Inline Win11 Acrylic Flyout */}
        {!isEditing ? (
          <div className="pt-3" style={{ borderTop: `1px solid ${palette.border}` }}>
            <button
              type="button"
              onClick={() => openEditor(kind)}
              title="调整间隔与休息时长"
              className="w-full px-2.5 py-1.5 -mx-0.5 rounded-[5px] text-[13px] transition cursor-pointer flex items-center justify-between group"
              style={{ color: palette.text }}
              onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = palette.subtleFill)}
              onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
            >
              <span className="inline-flex items-center gap-2 tabular">
                <span className="font-semibold">{track.intervalMinutes}m</span>
                <span style={{ color: palette.textSec, opacity: 0.55 }}>/</span>
                <span style={{ color: palette.textSec }}>{durDisplay}</span>
              </span>
              <SlidersHorizontal
                className="w-3.5 h-3.5 opacity-50 group-hover:opacity-95 transition"
                strokeWidth={1.8}
              />
            </button>
          </div>
        ) : (
          <div
            className="anim-flyout rounded-[6px] p-3 space-y-3"
            style={{
              backgroundColor: palette.acrylic,
              border: `1px solid ${palette.strongBorder}`,
            }}
          >
            <div className="space-y-1.5">
              <div className="text-[11px]" style={{ color: palette.textSec }}>
                快捷间隔
              </div>
              <div className="grid grid-cols-4 gap-1">
                {presets.map((m) => {
                  const active = draftInterval === m;
                  return (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setDraftInterval(m)}
                      className="py-1 rounded-[4px] text-[12px] font-medium tabular cursor-pointer transition"
                      style={{
                        backgroundColor: active ? palette.accent : palette.subtleFill,
                        color: active ? palette.accentText : palette.text,
                      }}
                    >
                      {m}m
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2 text-[12px]">
              <label className="space-y-1">
                <span style={{ color: palette.textSec }}>间隔 (分钟)</span>
                <input
                  type="number"
                  min={1}
                  max={240}
                  value={draftInterval}
                  onChange={(e) => setDraftInterval(Number(e.target.value))}
                  className="w-full h-7 px-2 rounded-[4px] tabular focus:outline-none"
                  style={{
                    backgroundColor: palette.controlFill,
                    border: `1px solid ${palette.strongBorder}`,
                    color: palette.text,
                  }}
                />
              </label>
              <label className="space-y-1">
                <span style={{ color: palette.textSec }}>休息 ({durUnitZh})</span>
                <input
                  type="number"
                  min={1}
                  max={300}
                  value={draftDuration}
                  onChange={(e) => setDraftDuration(Number(e.target.value))}
                  className="w-full h-7 px-2 rounded-[4px] tabular focus:outline-none"
                  style={{
                    backgroundColor: palette.controlFill,
                    border: `1px solid ${palette.strongBorder}`,
                    color: palette.text,
                  }}
                />
              </label>
            </div>

            <div className="flex justify-end gap-1.5">
              <button
                type="button"
                onClick={() => setEditing(null)}
                className="h-7 px-3 rounded-[4px] text-[12px] cursor-pointer"
                style={{ backgroundColor: palette.subtleFill, color: palette.text }}
              >
                取消
              </button>
              <button
                type="button"
                onClick={() => saveEditor(kind)}
                className="h-7 px-3 rounded-[4px] text-[12px] font-medium cursor-pointer"
                style={{ backgroundColor: palette.accent, color: palette.accentText }}
              >
                确定
              </button>
            </div>
          </div>
        )}
      </section>
    );
  };

  return (
    <div className="anim-page space-y-5">
      {/* Clean Header: Title on left, Sun/Moon + Settings Gear on right */}
      <div className="flex items-center justify-between pt-1">
        <h2 className="text-[20px] font-semibold tracking-tight">健康提醒</h2>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={toggleTheme}
            title={isDark ? "切换到浅色模式" : "切换到暗色模式"}
            aria-label={isDark ? "切换到浅色模式" : "切换到暗色模式"}
            className="w-8 h-8 rounded-[4px] inline-flex items-center justify-center transition cursor-pointer"
            style={{ color: palette.text }}
            onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = palette.subtleFill)}
            onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
          >
            {isDark ? (
              <Sun className="w-4 h-4" strokeWidth={1.75} />
            ) : (
              <Moon className="w-4 h-4" strokeWidth={1.75} />
            )}
          </button>

          <button
            type="button"
            onClick={onOpenSettings}
            title="设置"
            aria-label="打开设置"
            className="h-8 px-2.5 rounded-[4px] inline-flex items-center gap-1.5 text-[13px] transition cursor-pointer"
            style={{ color: palette.text }}
            onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = palette.subtleFill)}
            onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
          >
            <Settings className="w-4 h-4" strokeWidth={1.75} />
            <span>设置</span>
          </button>
        </div>
      </div>

      {/* Two Clean Cards: 护眼 & 休息 */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
        {renderCard("eye", "护眼", [15, 20, 30, 45], snapshot.eyeRemainingSeconds)}
        {renderCard("rest", "休息", [45, 60, 90, 120], snapshot.restRemainingSeconds)}
      </div>
    </div>
  );
};
