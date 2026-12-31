import { useId, useRef, useState } from "react";

/**
 * A text field that changes the model only when the user confirms, so it is one step to undo.
 *
 * Goes in a row that wraps, because its message takes the whole width below.
 */
export function DraftField({
  value,
  label,
  className,
  noteFor,
  onCommit,
}: {
  value: string;
  label: string;
  className: string;
  /** Something to explain about a text that is valid. */
  noteFor?: (text: string) => string | null;
  /** Changes the model. Gives the problem to explain, or null if it went well. */
  onCommit: (text: string) => Promise<string | null>;
}) {
  const messageId = useId();
  const [draft, setDraft] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const isConfirming = useRef(false);
  const restRef = useRef<HTMLSpanElement>(null);

  const commit = async (field: HTMLInputElement) => {
    const wasConfirming = isConfirming.current;
    isConfirming.current = false;
    if (draft === null || draft === value) {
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
  const message = problem ?? noteFor?.(text);
  return (
    <>
      <input
        aria-label={label}
        aria-invalid={problem !== null}
        aria-describedby={message ? messageId : undefined}
        spellCheck={false}
        value={text}
        className={`h-10 min-w-0 rounded-lg border bg-transparent px-2 text-text -outline-offset-2 hover:border-line ${problem ? "border-danger" : "border-transparent"} ${className}`}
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
            setDraft(null);
            setProblem(null);
          }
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
