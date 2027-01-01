import { useI18n } from "../i18n/I18nContext";
import type { ProjectStatus as Status } from "./useProject";

/** Says next to the name whether the changes are safe. */
export function ProjectStatus({
  kept,
  onExplain,
}: {
  kept: Status["kept"];
  /** Shows why it could not be saved. */
  onExplain: () => void;
}) {
  const { t } = useI18n();
  if (kept === "failed") {
    return (
      <button
        className="h-10 shrink-0 rounded-lg px-2 text-[13px] text-danger hover:bg-raised"
        onClick={onExplain}
      >
        {t("status.failed")}
      </button>
    );
  }
  return (
    <p
      role="status"
      title={kept === "draft" ? t("status.draftHint") : undefined}
      className="min-w-19 shrink-0 px-2 text-[13px] text-muted empty:hidden"
    >
      {kept !== "untouched" && t(`status.${kept}`)}
    </p>
  );
}
