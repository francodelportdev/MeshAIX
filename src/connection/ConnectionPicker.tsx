import { Pencil, Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import { BUTTON_CLASS } from "../project/buttons";
import { Dialog } from "../project/Dialog";
import { PrivacyNote } from "./PrivacyNote";
import { ProblemNotice } from "./ProblemNotice";
import { isLocal } from "./services";
import type { Connections, SavedConnection } from "./useConnections";

const ICON_CLASS = "grid size-11 shrink-0 place-items-center rounded-lg text-muted hover:bg-raised";

/** The saved connections, to pick the one to use. */
export function ConnectionPicker({
  connections,
  onAdd,
  onEdit,
  onClose,
}: {
  connections: Connections;
  onAdd: () => void;
  onEdit: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const { saved, chosen, problem, choose, remove } = connections;
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const list = useRef<HTMLFieldSetElement>(null);

  // The buttons of the question are not there anymore when it ends.
  useEffect(() => {
    if (deletingId !== null) return;
    const radios = list.current?.querySelectorAll<HTMLInputElement>("input") ?? [];
    ([...radios].find((radio) => radio.checked) ?? radios[0])?.focus();
  }, [deletingId]);

  const describeKey = ({ key, address }: SavedConnection) => {
    if (key === "session") return t("connection.sessionKey");
    return key === "none" && !isLocal(address) ? t("connection.noKey") : null;
  };
  const confirmDeleting = async (id: string) => {
    await remove(id);
    setDeletingId(null);
  };

  return (
    <Dialog
      title={t("connection.title")}
      text={t("connection.text")}
      onClose={onClose}
      content={
        <div className="mt-4 grid gap-4">
          <fieldset ref={list} className="grid min-w-0 gap-2">
            <legend className="mb-1.5 font-semibold">{t("connection.saved")}</legend>
            {saved.map((connection) => {
              const { id, name, model } = connection;
              const keyText = describeKey(connection);
              if (id === deletingId) {
                return (
                  <div
                    // Another key, so the button that gets the focus is a new one.
                    key={`${id}-question`}
                    role="group"
                    className="flex flex-wrap items-center gap-2 rounded-[10px] border border-line p-3"
                  >
                    <p className="mr-auto min-w-0 break-words">
                      {t("connection.deleteQuestion").replace("{name}", () => name)}
                    </p>
                    <button
                      autoFocus
                      className={BUTTON_CLASS.other}
                      onClick={() => setDeletingId(null)}
                    >
                      {t("connection.cancel")}
                    </button>
                    <button
                      className={`${BUTTON_CLASS.other} text-danger`}
                      onClick={() => void confirmDeleting(id)}
                    >
                      {t("connection.deleteConfirm")}
                    </button>
                  </div>
                );
              }
              return (
                <div
                  key={id}
                  className="flex items-center rounded-[10px] border border-line pr-1 has-checked:border-accent has-checked:bg-accent-soft"
                >
                  <label className="flex min-h-14 min-w-0 flex-1 cursor-pointer items-center gap-3 py-2 pl-3">
                    <input
                      type="radio"
                      name="connection"
                      className="size-4 shrink-0 accent-accent"
                      checked={id === chosen?.id}
                      onChange={() => void choose(id)}
                    />
                    <span className="min-w-0">
                      <span className="block truncate font-semibold">{name}</span>
                      <span className="block truncate font-mono text-[13px] text-muted">
                        {model}
                      </span>
                      {keyText && <span className="block text-[13px] text-muted">{keyText}</span>}
                    </span>
                  </label>
                  <button
                    aria-label={t("connection.edit").replace("{name}", () => name)}
                    title={t("connection.edit").replace("{name}", () => name)}
                    className={ICON_CLASS}
                    onClick={() => onEdit(id)}
                  >
                    <Pencil size={18} aria-hidden="true" />
                  </button>
                  <button
                    aria-label={t("connection.delete").replace("{name}", () => name)}
                    title={t("connection.delete").replace("{name}", () => name)}
                    className={`${ICON_CLASS} hover:text-danger`}
                    onClick={() => setDeletingId(id)}
                  >
                    <Trash2 size={18} aria-hidden="true" />
                  </button>
                </div>
              );
            })}
          </fieldset>
          {saved.some(({ key }) => key === "session") && (
            <p role="alert" className="rounded-lg border border-danger p-3 text-[13px]">
              {t("connection.noKeychain")}
            </p>
          )}
          {problem && <ProblemNotice problem={problem} />}
          {chosen && <PrivacyNote address={chosen.address} model={chosen.model} />}
        </div>
      }
    >
      <button className={BUTTON_CLASS.main} onClick={onClose}>
        {t("connection.close")}
      </button>
      <button className={`${BUTTON_CLASS.other} flex items-center gap-2`} onClick={onAdd}>
        <Plus size={16} aria-hidden="true" />
        {t("connection.add")}
      </button>
    </Dialog>
  );
}
