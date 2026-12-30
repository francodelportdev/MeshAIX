import { useI18n } from "../i18n/I18nContext";

/** The right panel, which describes the selected part. */
export function InspectorPanel() {
  const { t } = useI18n();
  return (
    <aside
      aria-label={t("inspector.title")}
      className="w-79 shrink-0 overflow-y-auto border-l border-line bg-panel p-4 text-muted"
    >
      {t("inspector.empty")}
    </aside>
  );
}
