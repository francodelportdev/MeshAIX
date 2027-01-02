import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { useI18n } from "../i18n/I18nContext";
import { BUTTON_CLASS } from "../project/buttons";
import { TextField } from "./TextField";

/** The ones that have the text, or all of them if it is already one of them. */
function findMatches(models: string[], text: string): string[] {
  const wanted = text.trim().toLowerCase();
  if (models.some((model) => model.toLowerCase() === wanted)) return models;
  return models.filter((model) => model.toLowerCase().includes(wanted));
}

/** The name of the model, to write it or to pick it from the list of the service. */
export function ModelField({
  value,
  models,
  isLooking,
  problem,
  onChange,
  onLook,
}: {
  value: string;
  /** Null until the service gives them. */
  models: string[] | null;
  isLooking: boolean;
  problem: string | null;
  onChange: (model: string) => void;
  onLook: () => void;
}) {
  const { t } = useI18n();
  const listId = useId();
  const field = useRef<HTMLInputElement>(null);
  const markedOption = useRef<HTMLButtonElement>(null);
  const [isOpen, setIsOpen] = useState(false);
  const [marked, setMarked] = useState(-1);
  const [shownModels, setShownModels] = useState(models);
  if (models !== shownModels) {
    setShownModels(models);
    setIsOpen(models !== null);
    setMarked(-1);
  }
  useEffect(() => {
    if (models) field.current?.focus();
  }, [models]);
  useEffect(() => {
    markedOption.current?.scrollIntoView?.({ block: "nearest" });
  }, [marked]);

  const matches = findMatches(models ?? [], value);
  const isListShown = isOpen && models !== null;
  const pick = (model: string) => {
    onChange(model);
    setIsOpen(false);
    setMarked(-1);
  };
  const handleKey = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || !models) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      setIsOpen(true);
      const step = event.key === "ArrowDown" ? 1 : -1;
      setMarked(Math.max(0, Math.min(matches.length - 1, marked + step)));
    }
    if (!isListShown) return;
    if (event.key === "Enter" && matches[marked]) {
      event.preventDefault();
      pick(matches[marked]);
    }
    if (event.key === "Escape") {
      // Only the list closes, not the window.
      event.preventDefault();
      event.stopPropagation();
      setIsOpen(false);
    }
  };
  const look = () => {
    if (isLooking) return;
    if (models) {
      setIsOpen(!isOpen);
      field.current?.focus();
    } else onLook();
  };

  const emptyText = models?.length === 0 ? "connection.noModels" : "connection.noMatch";
  return (
    <div
      className="grid gap-1.5"
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setIsOpen(false);
      }}
    >
      <div className="grid grid-cols-[1fr_auto] items-start gap-2">
        <TextField
          ref={field}
          label={t("connection.model")}
          role="combobox"
          aria-expanded={isListShown}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={isListShown && matches[marked] ? `${listId}-${marked}` : undefined}
          value={value}
          placeholder={t("connection.modelHint")}
          problem={problem}
          className="font-mono text-[13px]"
          onChange={(event) => {
            onChange(event.target.value);
            setMarked(-1);
            setIsOpen(true);
          }}
          onKeyDown={handleKey}
        />
        <button
          type="button"
          // Disabling it would take its focus, and that closes the list when it arrives.
          aria-disabled={isLooking}
          className={`${BUTTON_CLASS.other} mt-[26.5px] aria-disabled:opacity-50`}
          onClick={look}
        >
          {t(isLooking ? "connection.findingModels" : "connection.findModels")}
        </button>
      </div>
      {isListShown && matches.length === 0 && (
        <p role="status" className="text-[13px] text-muted">
          {t(emptyText)}
        </p>
      )}
      <div
        id={listId}
        role="listbox"
        aria-label={t("connection.models")}
        hidden={!isListShown || matches.length === 0}
        className="max-h-44 overflow-y-auto rounded-lg border border-line bg-bg"
      >
        {isListShown &&
          matches.map((model, index) => (
            <button
              key={model}
              ref={index === marked ? markedOption : undefined}
              id={`${listId}-${index}`}
              type="button"
              role="option"
              tabIndex={-1}
              aria-selected={index === marked}
              className="block min-h-9 w-full px-3 py-1.5 text-left font-mono text-[13px] break-all hover:bg-raised aria-selected:bg-accent-soft"
              // The focus stays in the field.
              onPointerDown={(event) => event.preventDefault()}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => pick(model)}
            >
              {model}
            </button>
          ))}
      </div>
    </div>
  );
}
