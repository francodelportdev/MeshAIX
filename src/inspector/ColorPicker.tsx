import { useState, type KeyboardEvent, type PointerEvent } from "react";
import { useI18n } from "../i18n/I18nContext";
import { useCanEdit } from "../layout/EditingContext";
import { toHex, toHsv, type Hsv } from "./color";
import { Slider, type LiveChange } from "./Slider";

const KEY_STEP = 0.02;

const KEY_MOVES: Partial<Record<string, [saturation: number, value: number]>> = {
  ArrowLeft: [-KEY_STEP, 0],
  ArrowRight: [KEY_STEP, 0],
  ArrowUp: [0, KEY_STEP],
  ArrowDown: [0, -KEY_STEP],
};

function limit(share: number): number {
  return Math.max(0, Math.min(1, share));
}

/** Picks a color by eye: its hue, and how strong and bright it is. */
export function ColorPicker({
  color,
  onPreview,
  onCommit,
}: LiveChange<string> & { color: string }) {
  const { t } = useI18n();
  const canEdit = useCanEdit();
  const [picked, setPicked] = useState<Hsv>(() => toHsv(color));
  // Grays have no hue, so the picked one is kept while it gives the same color.
  const shown = toHex(picked) === color ? picked : toHsv(color);

  const pick = (change: Partial<Hsv>) => {
    // A drag may still be going on when the agent starts.
    if (!canEdit) return;
    const next = { ...shown, ...change };
    setPicked(next);
    onPreview(toHex(next));
  };
  const pickAt = (event: PointerEvent<HTMLDivElement>) => {
    const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
    pick({
      saturation: limit((event.clientX - left) / width),
      value: limit(1 - (event.clientY - top) / height),
    });
  };
  const handleKey = (event: KeyboardEvent) => {
    const move = KEY_MOVES[event.key];
    if (!move) return;
    event.preventDefault();
    pick({ saturation: limit(shown.saturation + move[0]), value: limit(shown.value + move[1]) });
  };

  const percent = (share: number) => `${Math.round(share * 100)}%`;
  return (
    <div className="space-y-3">
      <div
        role="slider"
        tabIndex={0}
        aria-disabled={!canEdit}
        aria-label={t("color.shade")}
        aria-valuenow={Math.round(shown.saturation * 100)}
        aria-valuetext={`${percent(shown.saturation)}, ${percent(shown.value)}`}
        className="relative h-32 touch-none rounded-lg border border-line not-aria-disabled:cursor-crosshair aria-disabled:opacity-50"
        style={{
          background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, hsl(${shown.hue} 100% 50%))`,
        }}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          pickAt(event);
        }}
        onPointerMove={(event) => {
          if (event.currentTarget.hasPointerCapture(event.pointerId)) pickAt(event);
        }}
        onLostPointerCapture={onCommit}
        onKeyDown={handleKey}
        onKeyUp={(event) => {
          if (KEY_MOVES[event.key]) onCommit();
        }}
        onBlur={onCommit}
      >
        <span
          aria-hidden="true"
          className="pointer-events-none absolute size-4 -translate-x-1/2 translate-y-1/2 rounded-full border-2 border-white shadow-[0_0_0_1px_#000]"
          style={{
            left: percent(shown.saturation),
            bottom: percent(shown.value),
            background: color,
          }}
        />
      </div>
      <Slider
        label={t("color.hue")}
        value={Math.round(shown.hue)}
        max={359}
        text={`${Math.round(shown.hue)}°`}
        onPreview={(hue) => pick({ hue })}
        onCommit={onCommit}
      />
    </div>
  );
}
