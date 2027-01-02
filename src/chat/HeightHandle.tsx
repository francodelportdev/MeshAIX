import { useRef, type KeyboardEvent } from "react";
import { useI18n } from "../i18n/I18nContext";

const STEP = 24;

/** The upper edge of the chat. Dragging it, or the arrows, change the height of the conversation. */
export function HeightHandle({
  height,
  min,
  findMax,
  onChange,
  onReset,
}: {
  height: number;
  min: number;
  /** Gives the most that fits now. */
  findMax: () => number;
  onChange: (height: number) => void;
  onReset: () => void;
}) {
  const { t } = useI18n();
  const drag = useRef<{ y: number; height: number } | null>(null);
  const resize = (next: number) => onChange(Math.round(Math.max(min, Math.min(next, findMax()))));

  const handleKey = (event: KeyboardEvent) => {
    const next = { ArrowUp: height + STEP, ArrowDown: height - STEP, Home: min, End: Infinity }[
      event.key
    ];
    if (next === undefined) return;
    event.preventDefault();
    resize(next);
  };

  return (
    <div
      role="separator"
      aria-orientation="horizontal"
      aria-label={t("chat.resize")}
      aria-valuenow={height}
      aria-valuemin={min}
      aria-valuemax={Math.max(height, window.innerHeight)}
      tabIndex={0}
      title={t("chat.resize")}
      className="group grid h-3 shrink-0 cursor-row-resize touch-none place-items-center -outline-offset-2"
      onKeyDown={handleKey}
      onDoubleClick={onReset}
      onMouseDown={(event) => {
        // Otherwise the drag would select the texts on its way.
        event.preventDefault();
        event.currentTarget.focus({ preventScroll: true });
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { y: event.clientY, height };
      }}
      onPointerMove={(event) => {
        if (drag.current) resize(drag.current.height + drag.current.y - event.clientY);
      }}
      onLostPointerCapture={() => (drag.current = null)}
    >
      <span
        aria-hidden="true"
        className="h-1 w-10 rounded-full bg-line group-hover:bg-muted group-focus-visible:bg-accent"
      />
    </div>
  );
}
