import { useI18n } from "../i18n/I18nContext";
import { DraftField } from "./DraftField";
import { formatNumber, parseNumber, roundTo } from "./number";

/** What a number can be, and how it is shown. */
export interface NumberKind {
  /** The most decimals to show. The exact value stays until the user changes it. */
  decimals: number;
  /** How much an arrow adds. */
  step: number;
  min: number;
  max: number;
  /** Explains the limits. */
  rangeProblem: string;
}

/** A field for a number, rounded to read. The arrows change it, and show the change at once. */
export function NumberField({
  value,
  label,
  className,
  kind: { decimals, step, min, max, rangeProblem },
  onPreview,
  onCancel,
  onCommit,
}: {
  value: number;
  label: string;
  className: string;
  kind: NumberKind;
  onPreview: (value: number) => void;
  onCancel: () => void;
  /** Changes the model. Tells whether it could. */
  onCommit: (value: number) => Promise<boolean>;
}) {
  const { language, t } = useI18n();
  const commit = async (text: string) => {
    const typed = parseNumber(text);
    if (typed === null) return t("number.invalid");
    if (typed < min || typed > max) return rangeProblem;
    return (await onCommit(typed)) ? null : t("error.change");
  };
  const stepFrom = (text: string, direction: 1 | -1) => {
    const typed = parseNumber(text);
    if (typed === null) return null;
    const next = Math.max(min, Math.min(max, roundTo(typed + direction * step, decimals)));
    onPreview(next);
    return formatNumber(next, decimals, language);
  };
  return (
    <DraftField
      isNumber
      value={formatNumber(value, decimals, language)}
      label={label}
      className={`font-mono text-[13px] ${className}`}
      onStep={stepFrom}
      onCancel={onCancel}
      onCommit={commit}
    />
  );
}
