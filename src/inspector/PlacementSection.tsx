import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import type { ScenePart, Vector } from "../viewer/scene";
import { isGroupOnFloor } from "./group";
import { formatNumber } from "./number";
import { NumberField, type NumberKind } from "./NumberField";
import { Section } from "./Section";
import { Range } from "./Slider";
import type { TransformChange } from "./useTransformPreview";

const AXES = [
  { name: "X", color: "text-axis-x" },
  { name: "Y", color: "text-axis-y" },
  { name: "Z", color: "text-axis-z" },
];

type Kind = Omit<NumberKind, "rangeProblem"> & { range: MessageKey };

// The limits are the ones of the engine.
const POSITION: Kind = {
  decimals: 3,
  step: 0.01,
  min: -10_000,
  max: 10_000,
  range: "number.positionRange",
};
const ROTATION: Kind = {
  decimals: 1,
  step: 1,
  min: -36_000,
  max: 36_000,
  range: "number.rotationRange",
};
const SCALE: Kind = { decimals: 1, step: 1, min: 1, max: 10_000, range: "number.scaleRange" };
const SLIDER = { min: 50, max: 200 };

const BUTTON =
  "h-10 flex-1 rounded-lg border border-line px-2 text-[13px] font-semibold text-text hover:bg-raised disabled:text-muted disabled:opacity-50 disabled:hover:bg-transparent";

export interface PlacementActions {
  /** Shows a change without making it. */
  onPreview: (change: TransformChange) => void;
  onCancel: () => void;
  /** Makes the change that is shown, when a drag ends. */
  onRelease: () => void;
  /** Makes a change. Tells whether it could. */
  onCommit: (change: TransformChange) => Promise<boolean>;
  onPlaceOnFloor: () => void;
  onReset: () => void;
  onSelect: (partId: string) => void;
}

function changeAxis(axis: number, value: number): [number | null, number | null, number | null] {
  return [axis === 0 ? value : null, axis === 1 ? value : null, axis === 2 ? value : null];
}

/** Three fields, one for each axis. */
function AxisFields({
  partId,
  title,
  unit,
  values,
  kind,
  field,
  onPreview,
  onCancel,
  onCommit,
}: Pick<PlacementActions, "onPreview" | "onCancel" | "onCommit"> & {
  partId: string;
  title: string;
  unit: string;
  values: Vector;
  kind: Kind;
  field: "position" | "rotation";
}) {
  const { t } = useI18n();
  return (
    <div role="group" aria-label={`${title}, ${unit}`}>
      <p className="flex justify-between pb-1">
        <span className="text-text">{title}</span>
        <span className="text-[13px]">{unit}</span>
      </p>
      <div className="flex flex-wrap gap-x-2">
        {AXES.map(({ name, color }, axis) => (
          <div key={name} className="contents">
            <span
              aria-hidden="true"
              className={`pointer-events-none z-1 -mr-8 flex h-10 w-6 items-center pl-2 font-mono text-[13px] font-medium ${color}`}
            >
              {name}
            </span>
            <NumberField
              key={partId}
              value={values[axis]}
              label={`${title} ${name}`}
              className="flex-1 pr-1 pl-6"
              kind={{ ...kind, rangeProblem: t(kind.range) }}
              onPreview={(value) => onPreview({ [field]: changeAxis(axis, value) })}
              onCancel={onCancel}
              onCommit={(value) => onCommit({ [field]: changeAxis(axis, value) })}
            />
          </div>
        ))}
      </div>
    </div>
  );
}

/** Where the part is, and how it is turned and scaled. */
export function PlacementSection({
  part,
  parts,
  triedScale,
  isHelpOn,
  onPlaceOnFloor,
  onReset,
  onSelect,
  onRelease,
  ...changes
}: PlacementActions & {
  part: ScenePart;
  parts: ScenePart[];
  /** The scale that is being tried, in percent. */
  triedScale: number | undefined;
  isHelpOn: boolean;
}) {
  const { language, t } = useI18n();
  const { onPreview, onCancel, onCommit } = changes;
  const base = parts.find((other) => other.id === part.follows);
  const scale = triedScale ?? part.ownScale * 100;
  const scaleText = formatNumber(scale, SCALE.decimals, language);
  return (
    <Section
      name="placement"
      title={t("placement.title")}
      help={isHelpOn ? t("placement.help") : null}
    >
      {base && (
        <p className="flex items-baseline gap-1.5">
          {t("placement.follows")}
          <button
            className="min-w-0 truncate rounded font-semibold text-accent hover:underline"
            title={base.name}
            onClick={() => onSelect(base.id)}
          >
            {base.name}
          </button>
        </p>
      )}
      <AxisFields
        partId={part.id}
        title={t("placement.position")}
        unit={t("placement.meters")}
        values={part.pose.position}
        kind={POSITION}
        field="position"
        {...changes}
      />
      <AxisFields
        partId={part.id}
        title={t("placement.rotation")}
        unit={t("placement.degrees")}
        values={part.ownRotation}
        kind={ROTATION}
        field="rotation"
        {...changes}
      />
      <div role="group" aria-label={t("placement.scale")}>
        <p className="flex justify-between pb-1">
          <span className="text-text">{t("placement.scale")}</span>
          <span className="text-[13px]">%</span>
        </p>
        <div className="flex flex-wrap items-center gap-x-3">
          <div className="min-w-0 flex-1">
            <Range
              label={t("placement.scale")}
              value={Math.max(SLIDER.min, Math.min(SLIDER.max, Math.round(scale)))}
              min={SLIDER.min}
              max={SLIDER.max}
              text={`${scaleText}%`}
              onPreview={(value) => onPreview({ scale: value })}
              onCommit={onRelease}
            />
          </div>
          <NumberField
            key={part.id}
            value={scale}
            label={`${t("placement.scale")} %`}
            className="w-20 px-2 text-right"
            kind={{ ...SCALE, rangeProblem: t(SCALE.range) }}
            onPreview={(value) => onPreview({ scale: value })}
            onCancel={onCancel}
            onCommit={(value) => onCommit({ scale: value })}
          />
        </div>
      </div>
      <div className="flex gap-2">
        <button className={BUTTON} disabled={isGroupOnFloor(part, parts)} onClick={onPlaceOnFloor}>
          {t("placement.floor")}
        </button>
        <button
          className={BUTTON}
          title={t("placement.resetHint")}
          disabled={!part.isAdjusted}
          onClick={onReset}
        >
          {t("placement.reset")}
        </button>
      </div>
    </Section>
  );
}
