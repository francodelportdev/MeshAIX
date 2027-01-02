import { useId, type ComponentProps, type ReactNode } from "react";

export const FIELD_CLASS =
  "h-10 w-full min-w-0 rounded-lg border border-line bg-bg px-3 text-text aria-invalid:border-danger";

/** A text field with its name above, and its problem below. */
export function TextField({
  label,
  problem,
  note,
  ...options
}: ComponentProps<"input"> & { label: string; problem?: string | null; note?: ReactNode }) {
  const [fieldId, messageId] = [useId(), useId()];
  const message = problem ?? note;
  return (
    <div className="grid gap-1.5">
      <label htmlFor={fieldId} className="font-semibold">
        {label}
      </label>
      <input
        {...options}
        id={fieldId}
        spellCheck={false}
        autoComplete="off"
        aria-invalid={Boolean(problem)}
        aria-describedby={message ? messageId : undefined}
        className={`${FIELD_CLASS} ${options.className ?? ""}`}
      />
      {message && (
        <p
          id={messageId}
          role={problem ? "alert" : undefined}
          className={`text-[13px] ${problem ? "text-danger" : "text-muted"}`}
        >
          {message}
        </p>
      )}
    </div>
  );
}
