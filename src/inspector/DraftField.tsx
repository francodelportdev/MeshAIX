import { useEffect, useId, useRef, useState } from "react";
import { useCanEdit } from "../layout/EditingContext";

/**
 * A text field that changes the model only when the user confirms, so it is one step to undo.
 *
 * What is not confirmed when the agent starts is dropped, as with Escape.
 *
 * Goes in a row that wraps, because its message takes the whole width below.
 */
export function DraftField({
  value,
  label,
  className,
  isNumber = false,
  noteFor,
  onStep,
  onCancel,
  onCommit,
}: {
  value: string;
  label: string;
  className: string;
  /** Draws it as a box, with the keyboard for numbers on a touch screen. */
  isNumber?: boolean;
  /** Something to explain about a text that is valid. */
  noteFor?: (text: string) => string | null;
  /** Gives the text after pressing an arrow, or null if it cannot change. */
  onStep?: (text: string, direction: 1 | -1) => string | null;
  onCancel?: () => void;
  /** Changes the model. Gives the problem to explain, or null if it went well. */
  onCommit: (text: string) => Promise<string | null>;
}) {
  const messageId = useId();
  const canEdit = useCanEdit();
  const [draft, setDraft] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const isConfirming = useRef(false);
  const isStepping = useRef(false);
  const restRef = useRef<HTMLSpanElement>(null);

  if (!canEdit && (draft !== null || problem !== null)) {
    setDraft(null);
    setProblem(null);
  }
  useEffect(() => {
    if (!canEdit) isStepping.current = false;
  }, [canEdit]);

  const commit = async (field: HTMLInputElement) => {
    const wasConfirming = isConfirming.current;
    isConfirming.current = false;
    const hasStepped = isStepping.current;
    isStepping.current = false;
    // After an arrow, the text may be the old value while the engine still has a newer one.
    if (draft === null || (draft === value && !hasStepped)) {
      setDraft(null);
      setProblem(null);
      return;
    }
    const found = await onCommit(draft);
    setProblem(found);
    if (found === null) setDraft((current) => (current === draft ? null : current));
    else if (wasConfirming) field.focus();
  };

  const text = draft ?? value;
  const step = (direction: 1 | -1) => {
    const next = onStep?.(text, direction) ?? null;
    if (next === null) return;
    isStepping.current = true;
    setDraft(next);
    setProblem(null);
  };
  const message = problem ?? noteFor?.(text);
  return (
    <>
      <input
        aria-label={label}
        readOnly={!canEdit}
        aria-invalid={problem !== null}
        aria-describedby={message ? messageId : undefined}
        inputMode={isNumber ? "decimal" : "text"}
        spellCheck={false}
        value={text}
        className={`h-10 min-w-0 rounded-lg border -outline-offset-2 text-text read-only:text-muted ${isNumber ? "bg-bg" : "bg-transparent px-2 not-read-only:hover:border-line"} ${problem ? "border-danger" : isNumber ? "border-line" : "border-transparent"} ${className}`}
        onChange={(event) => {
          setDraft(event.target.value);
          setProblem(null);
        }}
        onKeyDown={(event) => {
          // This Enter only accepts a word from an input method, such as a Japanese one.
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter") {
            // Leaving the field gives Ctrl+Z back to the model. The focus stays near, or Tab would start over.
            isConfirming.current = true;
            restRef.current?.focus();
          }
          if (event.key === "Escape") {
            isStepping.current = false;
            setDraft(null);
            setProblem(null);
            onCancel?.();
          }
          if (onStep && canEdit && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
            event.preventDefault();
            step(event.key === "ArrowUp" ? 1 : -1);
          }
        }}
        onKeyUp={(event) => {
          // Holding an arrow is a single change.
          if (isStepping.current && event.key.startsWith("Arrow")) void commit(event.currentTarget);
        }}
        onBlur={(event) => void commit(event.currentTarget)}
      />
      <span ref={restRef} tabIndex={-1} className="absolute outline-none" />
      {message && (
        <p
          id={messageId}
          role={problem ? "alert" : "status"}
          className={`order-last basis-full pt-2 text-[13px] ${problem ? "text-danger" : "text-muted"}`}
        >
          {message}
        </p>
      )}
    </>
  );
}
