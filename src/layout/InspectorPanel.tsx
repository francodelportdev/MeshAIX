import { useI18n } from "../i18n/I18nContext";

/** The right panel, which describes the selected part. */
export function InspectorPanel() {
  const { t } = useI18n();
  return (
    <aside
      aria-label={t("inspector.title")}
      className="overflow-y-auto border-t border-r border-line bg-panel p-4 text-muted lg:border-t-0 lg:border-r-0 lg:border-l"
    >
      {t("inspector.empty")}
    </aside>
  );
}
