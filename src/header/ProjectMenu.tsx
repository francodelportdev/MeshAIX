import { Check, ChevronDown, ChevronRight } from "lucide-react";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { EXAMPLES } from "../examples/examples";
import { useI18n } from "../i18n/I18nContext";
import { LANGUAGE_NAMES, LANGUAGES } from "../i18n/languages";
import { useCanEdit } from "../layout/EditingContext";
import type { Project, RecentProject } from "../project/useProject";
import { isMac } from "../window/platform";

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

function MenuItem({
  text,
  letter,
  onClick,
}: {
  text: string;
  letter?: string;
  onClick: () => void;
}) {
  return (
    <button className={`${ITEM_CLASS} justify-between`} onClick={onClick}>
      {text}
      {letter && (
        <kbd className="font-sans text-[13px] text-muted">
          {isMac() ? `⌘${letter}` : `Ctrl+${letter}`}
        </kbd>
      )}
    </button>
  );
}

/** The last projects, which show under their own item. */
function RecentItems({
  recent,
  onOpen,
}: {
  recent: RecentProject[];
  onOpen: (path: string) => void;
}) {
  const { t } = useI18n();
  const [isOpen, setIsOpen] = useState(false);
  const Chevron = isOpen ? ChevronDown : ChevronRight;
  return (
    <>
      <button
        aria-expanded={isOpen}
        className={`${ITEM_CLASS} justify-between`}
        onClick={() => setIsOpen(!isOpen)}
      >
        {t("menu.recent")}
        <Chevron size={16} className="text-muted" aria-hidden="true" />
      </button>
      {isOpen &&
        recent.map(({ name, path }) => (
          <button key={path} title={path} className={ITEM_CLASS} onClick={() => onOpen(path)}>
            <span className="truncate pl-4">{name}</span>
          </button>
        ))}
    </>
  );
}

/** The name of the project, which opens the menu with its file, the examples and the language. */
export function ProjectMenu({ project }: { project: Project }) {
  const { language, pickLanguage, t } = useI18n();
  const canEdit = useCanEdit();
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

  const choose = (act: () => void) => {
    act();
    close();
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
        <span className="truncate">{project.name}</span>
        <ChevronDown size={16} className="shrink-0" aria-hidden="true" />
      </button>
      {isOpen && (
        <div
          data-tauri-drag-region="false"
          className="absolute top-12 left-0 z-10 max-h-[calc(100vh-4.5rem)] w-64 divide-y overflow-y-auto divide-line rounded-xl border border-line bg-panel shadow-lg"
        >
          <MenuGroup title={t("menu.examples")}>
            {EXAMPLES.map((example) => (
              <button
                key={example.label}
                className={ITEM_CLASS}
                onClick={() => choose(() => project.openExample(example))}
              >
                {t(example.label)}
              </button>
            ))}
          </MenuGroup>
          <MenuGroup title={t("menu.project")}>
            <MenuItem text={t("menu.new")} onClick={() => choose(project.create)} />
            <MenuItem text={t("menu.open")} letter="O" onClick={() => choose(project.open)} />
            {project.status.recent.length > 0 && (
              <RecentItems
                recent={project.status.recent}
                onOpen={(path) => choose(() => project.openRecent(path))}
              />
            )}
            <MenuItem text={t("menu.save")} letter="S" onClick={() => choose(project.save)} />
            <MenuItem text={t("menu.saveAs")} onClick={() => choose(project.saveAs)} />
          </MenuGroup>
          <MenuGroup title={t("menu.language")}>
            {LANGUAGES.map((option) => (
              <button
                key={option}
                lang={option}
                aria-pressed={option === language}
                // The names of an example change with it, and that changes the model.
                disabled={!canEdit}
                className={`${ITEM_CLASS} justify-between disabled:opacity-50 disabled:hover:bg-transparent`}
                onClick={() => choose(() => pickLanguage(option))}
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
