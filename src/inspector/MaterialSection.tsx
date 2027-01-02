import { useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import { useCanEdit } from "../layout/EditingContext";
import type { Material } from "../viewer/scene";
import { parseColor } from "./color";
import { ColorPicker } from "./ColorPicker";
import { DraftField } from "./DraftField";
import { Section } from "./Section";
import { Slider } from "./Slider";

const FINISHES: { label: MessageKey; metallic: number; roughness: number }[] = [
  { label: "finish.matte", metallic: 0, roughness: 0.9 },
  { label: "finish.satin", metallic: 0, roughness: 0.5 },
  { label: "finish.polished", metallic: 0, roughness: 0.15 },
  { label: "finish.metal", metallic: 0.9, roughness: 0.3 },
];

function toPercent(share: number): number {
  return Math.round(share * 100);
}

/** What the part looks like it is made of. */
export function MaterialSection({
  partId,
  material,
  isHelpOn,
  onPreview,
  onCommit,
  onChange,
}: {
  partId: string;
  material: Material;
  isHelpOn: boolean;
  /** Shows some values without changing the model yet. */
  onPreview: (change: Partial<Material>) => void;
  /** Changes the model to what is shown. */
  onCommit: () => void;
  /** Changes the model at once. Tells whether it could. */
  onChange: (change: Partial<Material>) => Promise<boolean>;
}) {
  const { t } = useI18n();
  const canEdit = useCanEdit();
  const [isPicking, setIsPicking] = useState(false);
  const { color, metallic, roughness } = material;

  const typeColor = async (text: string) => {
    const typed = parseColor(text);
    if (!typed) return t("color.invalid");
    return (await onChange({ color: typed })) ? null : t("error.change");
  };

  return (
    <Section
      name="material"
      title={t("material.title")}
      help={isHelpOn ? t("material.help") : null}
    >
      <div className="flex flex-wrap items-start gap-x-3">
        <span className="flex h-10 flex-1 items-center text-text">{t("color.title")}</span>
        <DraftField
          key={partId}
          value={color}
          label={t("color.code")}
          className="w-28 text-right font-mono text-[13px]"
          onCommit={typeColor}
        />
        <button
          aria-label={t("color.pick")}
          title={t("color.pick")}
          aria-expanded={isPicking}
          className="h-10 w-11 shrink-0 rounded-lg border border-line bg-raised p-1.5"
          onClick={() => setIsPicking(!isPicking)}
        >
          <span className="block h-full rounded border border-line" style={{ background: color }} />
        </button>
      </div>
      {isPicking && (
        <ColorPicker
          color={color}
          onPreview={(picked) => onPreview({ color: picked })}
          onCommit={onCommit}
        />
      )}
      <div role="group" aria-label={t("finish.title")}>
        <p className="pb-2 text-text">{t("finish.title")}</p>
        <div className="grid auto-cols-fr grid-flow-col rounded-lg border border-line bg-raised p-0.5">
          {FINISHES.map(({ label, ...finish }) => (
            <button
              key={label}
              disabled={!canEdit}
              aria-pressed={
                toPercent(metallic) === toPercent(finish.metallic) &&
                toPercent(roughness) === toPercent(finish.roughness)
              }
              className="h-10 rounded-md text-[13px] font-semibold text-text aria-pressed:bg-accent aria-pressed:text-on-accent disabled:opacity-50"
              onClick={() => void onChange(finish)}
            >
              {t(label)}
            </button>
          ))}
        </div>
      </div>
      <Slider
        label={t("material.roughness")}
        value={toPercent(roughness)}
        max={100}
        text={`${toPercent(roughness)}%`}
        ends={[t("material.shiny"), t("material.dull")]}
        onPreview={(percent) => onPreview({ roughness: percent / 100 })}
        onCommit={onCommit}
      />
      <Slider
        label={t("material.metal")}
        value={toPercent(metallic)}
        max={100}
        text={`${toPercent(metallic)}%`}
        ends={[t("material.noMetal"), t("material.pureMetal")]}
        onPreview={(percent) => onPreview({ metallic: percent / 100 })}
        onCommit={onCommit}
      />
    </Section>
  );
}
