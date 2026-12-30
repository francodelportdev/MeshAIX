import { Check, ChevronDown } from "lucide-react";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { EXAMPLES, type Example } from "../examples/examples";
import { useI18n } from "../i18n/I18nContext";
import { LANGUAGE_NAMES, LANGUAGES } from "../i18n/languages";

function MenuGroup({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <div role="group" aria-labelledby={id} className="py-2">
      <p id={id} className="px-4 py-1 text-[13px] text-muted">
        {title}
      </p>
      {children}
    </div>
  );
}

const ITEM_CLASS = "flex h-10 w-full items-center px-4 text-left -outline-offset-2 hover:bg-raised";

/** The name of the project, which opens the menu with the examples and the language. */
export function ProjectMenu({
  projectName,
  onOpenExample,
}: {
  projectName: string;
  onOpenExample: (example: Example) => void;
}) {
  const { language, pickLanguage, t } = useI18n();
  const [isOpen, setIsOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!isOpen) return;
    const closeOutside = (event: Event) => {
      if (!menu.current?.contains(event.target as Node)) setIsOpen(false);
    };
    document.addEventListener("pointerdown", closeOutside);
    document.addEventListener("focusin", closeOutside);
    return () => {
      document.removeEventListener("pointerdown", closeOutside);
      document.removeEventListener("focusin", closeOutside);
    };
  }, [isOpen]);

  const close = () => {
    setIsOpen(false);
    toggle.current?.focus();
  };

  return (
    <div
      ref={menu}
      className="relative min-w-0"
      onKeyDown={(event) => {
        if (event.key === "Escape" && isOpen) close();
      }}
    >
      <button
        ref={toggle}
        aria-expanded={isOpen}
        className="flex h-10 max-w-full items-center gap-2 rounded-lg px-3 text-muted hover:bg-raised aria-expanded:bg-raised"
        onClick={() => setIsOpen(!isOpen)}
      >
        <span className="truncate">{projectName}</span>
        <ChevronDown size={16} className="shrink-0" aria-hidden="true" />
      </button>
      {isOpen && (
        <div
          data-tauri-drag-region="false"
          className="absolute top-12 left-0 z-10 w-64 divide-y divide-line rounded-xl border border-line bg-panel shadow-lg"
        >
          <MenuGroup title={t("menu.examples")}>
            {EXAMPLES.map((example) => (
              <button
                key={example.label}
                className={ITEM_CLASS}
                onClick={() => {
                  onOpenExample(example);
                  close();
                }}
              >
                {t(example.label)}
              </button>
            ))}
          </MenuGroup>
          <MenuGroup title={t("menu.language")}>
            {LANGUAGES.map((option) => (
              <button
                key={option}
                lang={option}
                aria-pressed={option === language}
                className={`${ITEM_CLASS} justify-between`}
                onClick={() => {
                  pickLanguage(option);
                  close();
                }}
              >
                {LANGUAGE_NAMES[option]}
                {option === language && <Check size={16} aria-hidden="true" />}
              </button>
            ))}
          </MenuGroup>
        </div>
      )}
    </div>
  );
}
