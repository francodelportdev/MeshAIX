import { useI18n } from "../i18n/I18nContext";
import type { ScenePart } from "./scene";

/** Counts the parts and triangles of the model. */
export function ModelSummary({ parts }: { parts: ScenePart[] }) {
  const { language, t } = useI18n();
  const triangles = parts.reduce((sum, { geometry }) => sum + (geometry.index?.count ?? 0) / 3, 0);
  const show = (count: number) => count.toLocaleString(language);
  return (
    <dl className="pointer-events-none absolute top-3 left-3 rounded-lg border border-line bg-panel px-3 py-1 text-[13px] text-muted">
      <div className="flex gap-1.5">
        <dt>{t("viewer.parts")}</dt>
        <dd className="font-mono">{show(parts.length)}</dd>
      </div>
      <div className="flex gap-1.5">
        <dt>{t("viewer.triangles")}</dt>
        <dd className="font-mono">{show(triangles)}</dd>
      </div>
    </dl>
  );
}
