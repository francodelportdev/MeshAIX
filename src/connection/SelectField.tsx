import { ChevronDown } from "lucide-react";
import { useId, type ComponentProps } from "react";
import { FIELD_CLASS } from "./TextField";

/** A list to pick one option from, with its name above and a note below. */
export function SelectField({
  label,
  note,
  ...options
}: ComponentProps<"select"> & { label: string; note?: string }) {
  const [fieldId, noteId] = [useId(), useId()];
  return (
    <div className="grid gap-1.5">
      <label htmlFor={fieldId} className="font-semibold">
        {label}
      </label>
      <div className="relative">
        <select
          {...options}
          id={fieldId}
          aria-describedby={note ? noteId : undefined}
          className={`${FIELD_CLASS} appearance-none pr-9`}
        />
        <ChevronDown
          size={16}
          className="pointer-events-none absolute right-3 bottom-3 text-muted"
          aria-hidden="true"
        />
      </div>
      {note && (
        <p id={noteId} className="text-[13px] text-muted">
          {note}
        </p>
      )}
    </div>
  );
}
