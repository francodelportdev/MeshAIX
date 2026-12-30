import { useI18n } from "../i18n/I18nContext";
import type { ScenePart } from "../viewer/scene";

/** The right panel, which describes the selected part. */
export function InspectorPanel({ part }: { part: ScenePart | undefined }) {
  const { t } = useI18n();
  return (
    <aside
      aria-label={t("inspector.title")}
      className="overflow-y-auto border-t border-r border-line bg-panel p-4 text-muted lg:border-t-0 lg:border-r-0 lg:border-l"
    >
      {part ? (
        <>
          <h2 className="text-[18px] font-bold wrap-anywhere text-text">{part.name}</h2>
          <p className="font-mono text-xs">{part.id}</p>
        </>
      ) : (
        t("inspector.empty")
      )}
    </aside>
  );
}
