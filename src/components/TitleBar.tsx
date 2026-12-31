import React from "react";
import { ChevronLeft } from "lucide-react";
import type { FluentPalette } from "../types";
import { closeMainWindowToTray, minimizeMainWindow } from "../api";

interface TitleBarProps {
  showBack: boolean;
  onBack: () => void;
  palette: FluentPalette;
}

export const TitleBar: React.FC<TitleBarProps> = ({ showBack, onBack, palette }) => {
  return (
    <div
      data-tauri-drag-region
      className="h-8 flex items-center justify-between pl-3.5 select-none shrink-0"
      style={{ color: palette.text }}
    >
      <div className="flex items-center gap-1.5" data-tauri-drag-region>
        {showBack && (
          <button
            type="button"
            onClick={onBack}
            title="返回"
            aria-label="返回"
            className="w-7 h-6 -ml-1.5 rounded-[4px] inline-flex items-center justify-center transition cursor-pointer"
            onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = palette.subtleFill)}
            onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
          >
            <ChevronLeft className="w-4 h-4" strokeWidth={1.7} />
          </button>
        )}
        <span className="text-[12px] font-normal opacity-90 pointer-events-none">EyeEase</span>
      </div>

      <div className="flex items-center h-full">
        <button
          type="button"
          onClick={() => void minimizeMainWindow()}
          title="最小化"
          aria-label="最小化"
          className="w-11 h-full inline-flex items-center justify-center transition cursor-pointer"
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = palette.subtleFill)}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
        >
          <svg className="w-2.5 h-2.5" viewBox="0 0 10 10">
            <line x1="0" y1="5" x2="10" y2="5" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button
          type="button"
          onClick={() => void closeMainWindowToTray()}
          title="关闭到系统托盘"
          aria-label="关闭到系统托盘"
          className="w-11 h-full inline-flex items-center justify-center transition cursor-pointer hover:bg-[#C42B1C] hover:text-white"
        >
          <svg className="w-2.5 h-2.5" viewBox="0 0 10 10" stroke="currentColor" strokeWidth="1.1">
            <line x1="1" y1="1" x2="9" y2="9" />
            <line x1="9" y1="1" x2="1" y2="9" />
          </svg>
        </button>
      </div>
    </div>
  );
};
