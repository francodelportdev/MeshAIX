import { useI18n } from "../i18n/I18nContext";
import { partColor } from "../viewer/partColor";
import type { ScenePart } from "../viewer/scene";

/** The left panel, with the parts of the model. */
export function PartsPanel({ parts }: { parts: ScenePart[] }) {
  const { t } = useI18n();
  return (
    <aside
      aria-labelledby="parts-title"
      className="w-58 shrink-0 overflow-y-auto border-r border-line bg-panel py-4"
    >
      <h2 id="parts-title" className="px-4 pb-2 font-semibold">
        {t("parts.title")}
      </h2>
      <ul>
        {parts.map((part, index) => (
          <li key={part.id} className="flex h-10 items-center gap-3 px-4">
            <span
              aria-hidden="true"
              className="size-4 shrink-0 rounded"
              style={{ background: partColor(index) }}
            />
            <span className="truncate" title={part.name}>
              {part.name}
            </span>
          </li>
        ))}
      </ul>
    </aside>
  );
}
