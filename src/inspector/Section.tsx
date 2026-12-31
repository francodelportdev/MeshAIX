import { ChevronDown, ChevronRight } from "lucide-react";
import { useId, useState, type ReactNode } from "react";
import { readPreference, savePreference } from "../preferences";

const STATES = ["open", "closed"] as const;

/** A part of the inspector that the user can fold. Remembers if it is open. */
export function Section({
  name,
  title,
  help,
  startsClosed = false,
  children,
}: {
  /** Tells it apart from the others in the preferences. */
  name: string;
  title: string;
  /** What it is for, or null while the help is off. */
  help: string | null;
  /** For what few people need. */
  startsClosed?: boolean;
  children: ReactNode;
}) {
  const contentId = useId();
  const preference = `inspector.${name}`;
  const [isOpen, setIsOpen] = useState(
    () => (readPreference(preference, STATES) ?? (startsClosed ? "closed" : "open")) === "open",
  );
  const Icon = isOpen ? ChevronDown : ChevronRight;
  return (
    <section className="border-b border-line px-4 py-2">
      <h3>
        <button
          aria-expanded={isOpen}
          aria-controls={contentId}
          className="flex h-10 w-full items-center gap-2 rounded-lg font-semibold text-text"
          onClick={() => {
            savePreference(preference, isOpen ? "closed" : "open");
            setIsOpen(!isOpen);
          }}
        >
          <Icon size={16} aria-hidden="true" />
          {title}
        </button>
      </h3>
      <div id={contentId} hidden={!isOpen} className="space-y-4 pb-3">
        {help && <p className="rounded-lg bg-raised p-3 text-[13px] text-text">{help}</p>}
        {children}
      </div>
    </section>
  );
}
