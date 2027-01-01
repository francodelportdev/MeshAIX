import { X } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import { ErrorNotice } from "../layout/ErrorNotice";
import type { FileErrorCode } from "../viewer/useScene";
import { BUTTON_CLASS } from "./buttons";
import type { SaveProblem } from "./useProject";

/** What saving again in the same file means after each problem. */
const AGAIN: Partial<Record<FileErrorCode, MessageKey>> = {
  changed_file: "save.replace",
  missing_file: "save.recreate",
};

/** Explains why the project was not saved, and offers another way. */
export function SaveNotice({
  problem,
  hasFile,
  onSaveAs,
  onReplace,
  onClose,
}: {
  problem: SaveProblem;
  hasFile: boolean;
  onSaveAs: () => void;
  onReplace: () => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  return (
    <ErrorNotice error={problem} title={t("save.failed")}>
      <div className="mt-3 flex flex-wrap gap-2">
        <button className={BUTTON_CLASS.main} onClick={onSaveAs}>
          {t("menu.saveAs")}
        </button>
        {hasFile && (
          <button className={BUTTON_CLASS.other} onClick={onReplace}>
            {t(AGAIN[problem.code] ?? "save.retry")}
          </button>
        )}
      </div>
      <button
        aria-label={t("save.close")}
        title={t("save.close")}
        className="absolute top-1 right-1 grid size-11 place-items-center rounded-lg text-muted hover:text-text"
        onClick={onClose}
      >
        <X size={18} aria-hidden="true" />
      </button>
    </ErrorNotice>
  );
}
