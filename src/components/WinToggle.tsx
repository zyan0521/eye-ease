import React from "react";
import type { FluentPalette } from "../types";

interface WinToggleProps {
  checked: boolean;
  onChange: () => void;
  ariaLabel: string;
  palette: FluentPalette;
}

/**
 * Pixel-aligned Windows 11 Fluent 2 ToggleSwitch (40x20px pill, hollow bordered off-state).
 */
export const WinToggle: React.FC<WinToggleProps> = ({
  checked,
  onChange,
  ariaLabel,
  palette,
}) => {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      onClick={onChange}
      className="box-border w-10 h-5 rounded-full px-[3px] inline-flex items-center shrink-0 transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2"
      style={{
        backgroundColor: checked ? palette.accent : "transparent",
        border: `1px solid ${checked ? palette.accent : palette.toggleOffBorder}`,
      }}
    >
      <span
        className="block w-3 h-3 rounded-full transition-transform duration-150"
        style={{
          backgroundColor: checked ? palette.accentText : palette.toggleOffKnob,
          transform: checked ? "translateX(20px)" : "translateX(0px)",
        }}
      />
    </button>
  );
};
