import { useEffect, useRef, type ComponentProps } from "react";
import { useCanEdit } from "../layout/EditingContext";

/** What a control does with a value: show it while it moves, and keep it when it stops. */
export interface LiveChange<T> {
  onPreview: (value: T) => void;
  onCommit: () => void;
}

/** The bar of a slider. A drag, or a key held down, is a single change. */
export function Range({
  label,
  value,
  min = 0,
  max,
  text,
  onPreview,
  onCommit,
}: LiveChange<number> & {
  label: string;
  value: number;
  min?: number;
  max: number;
  /** The value as people read it. */
  text: string;
}) {
  const canEdit = useCanEdit();
  const inputRef = useRef<HTMLInputElement>(null);
  const isKeyHeld = useRef(false);
  const commitRef = useRef(onCommit);
  useEffect(() => {
    commitRef.current = onCommit;
  });

  useEffect(() => {
    const input = inputRef.current;
    // The `onChange` of React is for every move, and this one is for the end of a drag.
    const handleChange = () => {
      if (!isKeyHeld.current) commitRef.current();
    };
    input?.addEventListener("change", handleChange);
    return () => input?.removeEventListener("change", handleChange);
  }, []);

  useEffect(() => {
    // A disabled control does not tell when its key is released.
    if (!canEdit) isKeyHeld.current = false;
  }, [canEdit]);

  const releaseKey = () => {
    if (!isKeyHeld.current) return;
    isKeyHeld.current = false;
    onCommit();
  };

  return (
    <input
      ref={inputRef}
      type="range"
      disabled={!canEdit}
      aria-label={label}
      aria-valuetext={text}
      min={min}
      max={max}
      value={value}
      className="my-1 h-6 w-full accent-accent enabled:cursor-pointer disabled:opacity-50"
      onChange={(event) => onPreview(event.target.valueAsNumber)}
      onPointerDown={() => {
        // A drag that ends where it began gives no change event.
        window.addEventListener("pointerup", () => commitRef.current(), { once: true });
      }}
      onKeyDown={(event) => {
        if (event.key !== "Tab") isKeyHeld.current = true;
      }}
      onKeyUp={releaseKey}
      onBlur={releaseKey}
    />
  );
}

/** A slider that says what each end means. */
export function Slider({
  ends,
  ...range
}: ComponentProps<typeof Range> & { ends?: [left: string, right: string] }) {
  return (
    <label className="block">
      <span className="flex justify-between">
        <span className="text-text">{range.label}</span>
        <span className="font-mono text-[13px] text-text">{range.text}</span>
      </span>
      <Range {...range} />
      {ends && (
        <span aria-hidden="true" className="flex justify-between text-xs">
          <span>{ends[0]}</span>
          <span>{ends[1]}</span>
        </span>
      )}
    </label>
  );
}
