import { Eye, EyeOff } from "lucide-react";
import { useEffect, useRef, type KeyboardEvent } from "react";
import { useI18n } from "../i18n/I18nContext";
import type { ScenePart } from "../viewer/scene";
import { useCanEdit } from "./EditingContext";

interface PartActions {
  onSelect: (partId: string) => void;
  /** Frames a part in the viewer. */
  onFrame: (part: ScenePart) => void;
  onSetVisibility: (partId: string, isVisible: boolean) => void;
}

function PartRow({
  part,
  isSelected,
  isReachable,
  onSelect,
  onFrame,
  onSetVisibility,
}: PartActions & {
  part: ScenePart;
  isSelected: boolean;
  /** Tells whether Tab stops here. The arrows reach the rest. */
  isReachable: boolean;
}) {
  const { t } = useI18n();
  const canEdit = useCanEdit();
  const rowRef = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (isSelected) rowRef.current?.scrollIntoView({ block: "nearest" });
  }, [isSelected]);

  const { id, name, isVisible, material } = part;
  const Icon = isVisible ? Eye : EyeOff;
  const action = `${t(isVisible ? "parts.hide" : "parts.show")}: ${name}`;
  const tabIndex = isReachable ? 0 : -1;
  return (
    <li
      ref={rowRef}
      className={`mx-2 flex h-10 items-center rounded-lg ${isSelected ? "bg-accent-soft font-semibold" : "hover:bg-raised"}`}
    >
      <button
        aria-current={isSelected}
        tabIndex={tabIndex}
        title={name}
        className={`flex h-full min-w-0 flex-1 items-center gap-3 rounded-lg pl-2 text-left -outline-offset-2 ${isVisible ? "" : "text-muted"}`}
        onClick={() => onSelect(id)}
        onDoubleClick={() => onFrame(part)}
        onKeyDown={(event) => {
          if (event.key !== "Enter") return;
          event.preventDefault();
          onSelect(id);
          onFrame(part);
        }}
      >
        <span
          aria-hidden="true"
          className="size-4 shrink-0 rounded border border-line"
          style={{ background: material.color }}
        />
        <span className="truncate">{name}</span>
        {!isVisible && (
          <span className="ml-auto shrink-0 text-xs font-normal">{t("parts.hidden")}</span>
        )}
      </button>
      <button
        aria-label={action}
        title={action}
        tabIndex={tabIndex}
        // Without `disabled`, the arrows still go down this column.
        aria-disabled={!canEdit}
        className="grid h-full w-11 shrink-0 place-items-center rounded-lg text-muted -outline-offset-2 not-aria-disabled:hover:text-text aria-disabled:opacity-40"
        onClick={() => {
          if (canEdit) onSetVisibility(id, !isVisible);
        }}
      >
        <Icon size={18} aria-hidden="true" />
      </button>
    </li>
  );
}

function nextIndex(key: string, index: number, count: number): number | null {
  switch (key) {
    case "ArrowUp":
      return Math.max(0, index - 1);
    case "ArrowDown":
      return Math.min(count - 1, index + 1);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}

/** The left panel, with the parts of the model. */
export function PartsPanel({
  parts,
  selectedId,
  ...actions
}: PartActions & { parts: ScenePart[]; selectedId: string | null }) {
  const { t } = useI18n();
  const reachableId = selectedId ?? parts[0]?.id;
  const listRef = useRef<HTMLUListElement>(null);
  const focusedColumn = useRef<number | null>(null);

  useEffect(() => {
    // Deleting the focused row leaves the focus nowhere, and the arrows would stop working.
    if (focusedColumn.current === null || document.activeElement !== document.body) return;
    const row = parts.findIndex((part) => part.id === reachableId);
    const target = listRef.current?.children[row]?.children[focusedColumn.current];
    (target as HTMLElement | undefined)?.focus();
  }, [parts, reachableId]);

  const handleKey = (event: KeyboardEvent<HTMLUListElement>) => {
    const rows = [...event.currentTarget.children];
    const row = rows.findIndex((item) => item.contains(event.target as Node));
    const next = nextIndex(event.key, row, rows.length);
    if (next === null || row < 0 || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    // Going down the column of eyes, to hide several parts, stays in it.
    const column = [...rows[row].children].indexOf(event.target as Element);
    (rows[next].children[column] as HTMLElement).focus();
    actions.onSelect(parts[next].id);
  };

  return (
    <aside
      aria-labelledby="parts-title"
      className="flex min-h-0 flex-col border-r border-line bg-panel pt-4"
    >
      <h2 id="parts-title" className="px-4 pb-2 font-semibold">
        {t("parts.title")}
      </h2>
      <ul
        ref={listRef}
        className="min-h-0 flex-1 scroll-py-2 overflow-y-auto pb-4"
        onKeyDown={handleKey}
        onFocus={({ target }) => {
          focusedColumn.current = [...(target.parentElement?.children ?? [])].indexOf(target);
        }}
        onBlur={() => {
          focusedColumn.current = null;
        }}
      >
        {parts.map((part) => (
          <PartRow
            key={part.id}
            part={part}
            isSelected={part.id === selectedId}
            isReachable={part.id === reachableId}
            {...actions}
          />
        ))}
      </ul>
    </aside>
  );
}
