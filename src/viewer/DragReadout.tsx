import type { Vector2 } from "three";
import { useI18n } from "../i18n/I18nContext";
import type { Language } from "../i18n/languages";
import { formatNumber } from "../inspector/number";
import type { HandleMode } from "./handles";

const AXES = [
  { letter: "X", color: "text-axis-x" },
  { letter: "Y", color: "text-axis-y" },
  { letter: "Z", color: "text-axis-z" },
];

/** What a drag is doing, to read next to the pointer. */
export interface Readout {
  mode: HandleMode;
  axis: number | null;
  amount: number;
  pointer: Vector2;
}

/** Writes how far a drag went, or the final scale. */
export function describeDrag(mode: HandleMode, amount: number, language: Language): string {
  if (mode === "scale") return `${formatNumber(amount, 1, language)} %`;
  const size = formatNumber(Math.abs(amount), mode === "move" ? 3 : 1, language);
  const sign = size === "0" ? "" : amount < 0 ? "−" : "+";
  return `${sign}${size}${mode === "move" ? " m" : "°"}`;
}

/** Shows the value of the drag next to the pointer, inside the view. */
export function DragReadout({ mode, axis, amount, pointer }: Readout) {
  const { language } = useI18n();
  return (
    <output
      className="pointer-events-none absolute flex gap-1.5 rounded-lg border border-line bg-panel px-2.5 py-1 font-mono text-[13px] whitespace-nowrap text-text"
      style={{
        left: `clamp(8px, ${pointer.x + 18}px, 100% - 128px)`,
        top: `clamp(8px, ${pointer.y - 40}px, 100% - 40px)`,
      }}
    >
      {axis !== null && <span className={AXES[axis].color}>{AXES[axis].letter}</span>}
      {describeDrag(mode, amount, language)}
    </output>
  );
}
