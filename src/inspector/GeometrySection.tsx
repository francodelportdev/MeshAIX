import { useI18n } from "../i18n/I18nContext";
import { triangleCount, type ScenePart } from "../viewer/scene";
import { formatNumber } from "./number";
import { Section } from "./Section";

/** The size of a part in meters. Turning it does not change it. */
function measure({ geometry, pose }: ScenePart): number[] {
  if (!geometry.boundingBox) geometry.computeBoundingBox();
  const box = geometry.boundingBox;
  if (!box || box.isEmpty()) return [0, 0, 0];
  const { min, max } = box;
  return [max.x - min.x, max.y - min.y, max.z - min.z].map((side) => side * pose.scale);
}

/** How big the part is, and how heavy for a game. */
export function GeometrySection({ part, isHelpOn }: { part: ScenePart; isHelpOn: boolean }) {
  const { language, t } = useI18n();
  const sides = measure(part).map((side) => formatNumber(side, 3, language));
  return (
    <Section
      name="geometry"
      title={t("geometry.title")}
      help={isHelpOn ? t("geometry.help") : null}
      startsClosed
    >
      <dl className="space-y-3">
        <div>
          <dt>{t("geometry.size")}</dt>
          <dd className="font-mono text-[13px] text-text">{sides.join(" × ")} m</dd>
        </div>
        <div className="flex justify-between">
          <dt>{t("geometry.triangles")}</dt>
          <dd className="font-mono text-[13px] text-text">
            {triangleCount(part).toLocaleString(language)}
          </dd>
        </div>
      </dl>
    </Section>
  );
}
