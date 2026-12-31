import React, { useEffect, useState } from "react";
import {
  formatMmSs,
  type BreakKind,
  type FluentPalette,
  type ReminderMode,
} from "../types";

interface ReminderViewProps {
  kind: BreakKind;
  mode: ReminderMode;
  durationSeconds: number;
  palette: FluentPalette;
  onDismiss: () => void;
}

export const ReminderView: React.FC<ReminderViewProps> = ({
  kind,
  mode,
  durationSeconds,
  palette,
  onDismiss,
}) => {
  const [resting, setResting] = useState(mode === "overlay");
  const [remaining, setRemaining] = useState(durationSeconds);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onDismiss();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onDismiss]);

  useEffect(() => {
    if (!resting) return;
    if (remaining <= 0) {
      onDismiss();
      return;
    }
    const id = window.setInterval(() => {
      setRemaining((prev) => {
        if (prev <= 1) {
          window.clearInterval(id);
          onDismiss();
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [resting, remaining, onDismiss]);

  const isEye = kind === "eye";
  const title = isEye ? "该护眼了" : "该休息一下了";
  const durShort =
    durationSeconds >= 60 && durationSeconds % 60 === 0
      ? `${durationSeconds / 60}m`
      : `${durationSeconds}s`;
  const desc = isEye
    ? `抬头看看远处，让眼睛放松 ${durShort}。`
    : `起身活动一下或喝口水，放松 ${durShort}。`;

  const displayTime = resting
    ? remaining >= 60
      ? formatMmSs(remaining)
      : `${remaining}s`
    : durShort;

  if (mode === "toast") {
    return (
      <div className="w-full h-full flex items-center justify-center p-2">
        <div
          className="anim-toast w-full rounded-[8px] p-4 space-y-3.5"
          style={{
            backgroundColor: palette.acrylic,
            border: `1px solid ${palette.strongBorder}`,
            boxShadow: "0 12px 32px rgba(0,0,0,0.20)",
            color: palette.text,
          }}
        >
          <div className="space-y-1">
            <div className="flex items-center justify-between">
              <span className="text-[14px] font-semibold">{title}</span>
              <span
                className="text-[12px] font-semibold tabular"
                style={{ color: palette.accent }}
              >
                {displayTime}
              </span>
            </div>
            <p className="text-[13px] leading-relaxed" style={{ color: palette.textSec }}>
              {desc}
            </p>
          </div>

          <div className="grid grid-cols-2 gap-2 text-[13px]">
            <button
              type="button"
              onClick={() => setResting(true)}
              disabled={resting}
              className="h-8 rounded-[4px] font-medium cursor-pointer transition disabled:opacity-75"
              style={{ backgroundColor: palette.accent, color: palette.accentText }}
            >
              {resting ? `休息中 ${displayTime}` : "开始休息"}
            </button>
            <button
              type="button"
              onClick={onDismiss}
              className="h-8 rounded-[4px] font-medium cursor-pointer transition"
              style={{
                backgroundColor: palette.controlFill,
                border: `1px solid ${palette.strongBorder}`,
                color: palette.text,
              }}
            >
              跳过
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (mode === "modal") {
    return (
      <div className="w-full h-full flex items-center justify-center p-2">
        <div
          className="anim-page w-full max-w-[380px] rounded-[8px] overflow-hidden"
          style={{
            backgroundColor: palette.card,
            border: `1px solid ${palette.strongBorder}`,
            boxShadow: "0 24px 56px rgba(0,0,0,0.26)",
            color: palette.text,
          }}
        >
          <div className="p-6 space-y-2">
            <h3 className="text-[18px] font-semibold">{title}</h3>
            <p className="text-[14px] leading-relaxed" style={{ color: palette.textSec }}>
              {desc}
            </p>
            <div
              className="text-[34px] font-semibold tabular pt-2"
              style={{ color: palette.accent }}
            >
              {displayTime}
            </div>
          </div>

          <div
            className="px-6 py-4 grid grid-cols-2 gap-2 text-[13px]"
            style={{
              backgroundColor: palette.mica,
              borderTop: `1px solid ${palette.border}`,
            }}
          >
            <button
              type="button"
              onClick={() => setResting(true)}
              disabled={resting}
              className="h-8 rounded-[4px] font-medium cursor-pointer transition disabled:opacity-75"
              style={{ backgroundColor: palette.accent, color: palette.accentText }}
            >
              {resting ? "休息中..." : "开始休息"}
            </button>
            <button
              type="button"
              onClick={onDismiss}
              className="h-8 rounded-[4px] font-medium cursor-pointer transition"
              style={{
                backgroundColor: palette.controlFill,
                border: `1px solid ${palette.strongBorder}`,
                color: palette.text,
              }}
            >
              跳过
            </button>
          </div>
        </div>
      </div>
    );
  }

  // Fullscreen soft Acrylic overlay with calm breathing ring
  const circ = 2 * Math.PI * 40;
  const progressOffset = circ * (1 - remaining / Math.max(1, durationSeconds));

  return (
    <div
      className="w-full h-full flex flex-col items-center justify-center p-6 text-center"
      style={{
        backgroundColor: palette.overlay,
        backdropFilter: "blur(24px)",
        color: palette.text,
      }}
    >
      <div className="anim-page max-w-sm space-y-6">
        <div className="relative w-28 h-28 mx-auto flex items-center justify-center anim-breathe">
          <svg className="w-28 h-28 -rotate-90" viewBox="0 0 100 100">
            <circle
              cx="50"
              cy="50"
              r="40"
              fill="none"
              stroke={palette.strongBorder}
              strokeWidth="3"
            />
            <circle
              cx="50"
              cy="50"
              r="40"
              fill="none"
              stroke={palette.accent}
              strokeWidth="3.5"
              strokeLinecap="round"
              strokeDasharray={circ}
              strokeDashoffset={progressOffset}
              style={{ transition: "stroke-dashoffset 0.9s linear" }}
            />
          </svg>
          <span className="absolute text-[22px] font-semibold tabular">{displayTime}</span>
        </div>

        <div className="space-y-1.5">
          <h3 className="text-[20px] font-semibold">{title}</h3>
          <p className="text-[14px]" style={{ color: palette.textSec }}>
            {desc}
          </p>
        </div>

        <button
          type="button"
          onClick={onDismiss}
          className="h-8 px-6 rounded-[4px] text-[13px] font-medium cursor-pointer transition"
          style={{
            backgroundColor: palette.controlFill,
            border: `1px solid ${palette.strongBorder}`,
            color: palette.text,
          }}
        >
          跳过 (Esc)
        </button>
      </div>
    </div>
  );
};
