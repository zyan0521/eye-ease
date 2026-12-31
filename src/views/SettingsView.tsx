import React from "react";
import { WinToggle } from "../components/WinToggle";
import {
  MODE_LABELS,
  type AppConfig,
  type BreakKind,
  type FluentPalette,
  type ReminderMode,
} from "../types";

interface SettingsViewProps {
  config: AppConfig;
  palette: FluentPalette;
  onUpdateConfig: (next: AppConfig) => void;
  onPreview: (kind: BreakKind) => void;
}

const MODES: ReminderMode[] = ["toast", "modal", "overlay"];

export const SettingsView: React.FC<SettingsViewProps> = ({
  config,
  palette,
  onUpdateConfig,
  onPreview,
}) => {
  const setTrackMode = (kind: BreakKind, mode: ReminderMode) => {
    onUpdateConfig({
      ...config,
      [kind]: {
        ...config[kind],
        mode,
      },
    });
  };

  const renderModeGroup = (kind: BreakKind, title: string) => {
    const current = config[kind].mode;
    return (
      <div
        className="rounded-[8px] p-4 space-y-3"
        style={{ backgroundColor: palette.card, border: `1px solid ${palette.border}` }}
      >
        <div className="flex items-center justify-between">
          <span className="text-[14px] font-medium">{title}</span>
          <button
            type="button"
            onClick={() => onPreview(kind)}
            className="h-7 px-3 rounded-[4px] text-[12px] font-medium cursor-pointer transition"
            style={{
              backgroundColor: palette.controlFill,
              border: `1px solid ${palette.strongBorder}`,
              color: palette.text,
            }}
          >
            试看效果
          </button>
        </div>

        {/* Clean single-line Win11 RadioCard boxes */}
        <div className="grid grid-cols-3 gap-2">
          {MODES.map((m) => {
            const selected = current === m;
            return (
              <button
                key={m}
                type="button"
                onClick={() => setTrackMode(kind, m)}
                className="px-3 py-2.5 rounded-[6px] transition cursor-pointer flex items-center gap-2"
                style={{
                  backgroundColor: selected ? palette.accentSoft : palette.subtleFill,
                  border: `1.5px solid ${selected ? palette.accent : "transparent"}`,
                }}
              >
                <span
                  className="w-4 h-4 rounded-full shrink-0 box-border"
                  style={{
                    border: selected
                      ? `5px solid ${palette.accent}`
                      : `1.5px solid ${palette.toggleOffBorder}`,
                    backgroundColor: selected ? palette.accentText : "transparent",
                  }}
                />
                <span className="text-[13px] font-medium">{MODE_LABELS[m]}</span>
              </button>
            );
          })}
        </div>
      </div>
    );
  };

  return (
    <div className="anim-page space-y-4 overflow-y-auto max-h-[360px] pr-1">
      <div className="pt-1">
        <h2 className="text-[20px] font-semibold tracking-tight">设置</h2>
      </div>

      {/* Group 1: Reminder Modes */}
      <div className="space-y-2">
        <div className="text-[12px] font-semibold px-0.5" style={{ color: palette.textSec }}>
          提醒方式
        </div>
        {renderModeGroup("eye", "护眼提醒方式")}
        {renderModeGroup("rest", "休息提醒方式")}
      </div>

      {/* Group 2: Smart DND & System (Win11 SettingsCards) */}
      <div className="space-y-2">
        <div className="text-[12px] font-semibold px-0.5" style={{ color: palette.textSec }}>
          智能防打扰
        </div>
        <div
          className="rounded-[8px] divide-y overflow-hidden"
          style={{
            backgroundColor: palette.card,
            border: `1px solid ${palette.border}`,
          }}
        >
          <div
            className="px-4 py-3.5 flex items-center justify-between gap-4"
            style={{ borderColor: palette.border }}
          >
            <div>
              <div className="text-[14px]">全屏时自动暂停</div>
              <div className="text-[12px]" style={{ color: palette.textSec }}>
                全屏视频、演示或游戏时不打扰
              </div>
            </div>
            <WinToggle
              checked={config.pauseOnFullscreen}
              onChange={() =>
                onUpdateConfig({ ...config, pauseOnFullscreen: !config.pauseOnFullscreen })
              }
              ariaLabel="全屏时自动暂停"
              palette={palette}
            />
          </div>

          <div
            className="px-4 py-3.5 flex items-center justify-between gap-4"
            style={{ borderColor: palette.border }}
          >
            <div>
              <div className="text-[14px]">离开电脑自动重置计时</div>
              <div className="text-[12px]" style={{ color: palette.textSec }}>
                键鼠无操作超过设定时长后重新计时
              </div>
            </div>
            <div className="flex items-center gap-2.5">
              <select
                aria-label="空闲重置分钟数"
                value={config.idleResetMinutes}
                onChange={(e) =>
                  onUpdateConfig({ ...config, idleResetMinutes: Number(e.target.value) })
                }
                className="h-7 px-2 rounded-[4px] text-[12px] cursor-pointer focus:outline-none"
                style={{
                  backgroundColor: palette.controlFill,
                  border: `1px solid ${palette.strongBorder}`,
                  color: palette.text,
                }}
              >
                {[3, 5, 10, 15].map((n) => (
                  <option key={n} value={n}>
                    {n} 分钟
                  </option>
                ))}
              </select>
              <WinToggle
                checked={config.idleResetEnabled}
                onChange={() =>
                  onUpdateConfig({ ...config, idleResetEnabled: !config.idleResetEnabled })
                }
                ariaLabel="离开电脑自动重置计时"
                palette={palette}
              />
            </div>
          </div>

          <div
            className="px-4 py-3.5 flex items-center justify-between gap-4"
            style={{ borderColor: palette.border }}
          >
            <div>
              <div className="text-[14px]">开机自动启动</div>
              <div className="text-[12px]" style={{ color: palette.textSec }}>
                登录后静默驻留系统托盘
              </div>
            </div>
            <WinToggle
              checked={config.autostart}
              onChange={() => onUpdateConfig({ ...config, autostart: !config.autostart })}
              ariaLabel="开机自动启动"
              palette={palette}
            />
          </div>
        </div>
      </div>
    </div>
  );
};
