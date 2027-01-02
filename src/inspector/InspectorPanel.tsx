import { CircleQuestionMark, Eye, EyeOff, Trash2 } from "lucide-react";
import { useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import { useCanEdit } from "../layout/EditingContext";
import { readPreference, savePreference } from "../preferences";
import type { Material, ScenePart } from "../viewer/scene";
import { DraftField } from "./DraftField";
import { GeometrySection } from "./GeometrySection";
import { MaterialSection } from "./MaterialSection";
import { isNameTaken, isUsableName } from "./partName";
import { PlacementSection } from "./PlacementSection";
import type { TransformPreview } from "./useTransformPreview";

const HELP_PREFERENCE = "inspector.help";
const ICON_BUTTON =
  "grid size-11 shrink-0 place-items-center rounded-lg text-muted enabled:hover:bg-raised enabled:hover:text-text disabled:opacity-40 aria-pressed:bg-accent-soft aria-pressed:text-text";

interface PartEdits {
  /** Changes the name. Tells whether the engine took it. */
  onRename: (partId: string, name: string) => Promise<boolean>;
  onSetVisibility: (partId: string, isVisible: boolean) => void;
  onDelete: (partId: string) => void;
  /** Shows a material without changing the model yet. */
  onPreviewMaterial: (partId: string, change: Partial<Material>) => void;
  /** Changes the model to the material that is shown. */
  onCommitMaterial: () => void;
  /** Tries and makes moves, turns and scales. */
  transform: Omit<TransformPreview, "parts">;
  onPlaceOnFloor: (partId: string) => void;
  onReset: (partId: string) => void;
  onSelect: (partId: string) => void;
  /** Changes the material at once. Tells whether it could. */
  onChangeMaterial: (partId: string, change: Partial<Material>) => Promise<boolean>;
}

function PartInspector({
  part,
  parts,
  onRename,
  onSetVisibility,
  onDelete,
  onPreviewMaterial,
  onCommitMaterial,
  onChangeMaterial,
  transform,
  onPlaceOnFloor,
  onReset,
  onSelect,
}: PartEdits & { part: ScenePart; parts: ScenePart[] }) {
  const { t } = useI18n();
  const canEdit = useCanEdit();
  const [isHelpOn, setIsHelpOn] = useState(() => readPreference(HELP_PREFERENCE, ["on"]) === "on");
  const { id, name, isVisible, material } = part;
  const VisibilityIcon = isVisible ? Eye : EyeOff;
  const visibilityLabel = t(isVisible ? "parts.hide" : "parts.show");
  const rename = async (text: string) => {
    if (!isUsableName(text)) return t("error.name");
    return (await onRename(id, text)) ? null : t("error.change");
  };

  return (
    <>
      <div className="border-b border-line p-4">
        <div className="flex flex-wrap items-start">
          <span
            aria-hidden="true"
            className="mr-1 size-11 shrink-0 rounded-lg border border-line"
            style={{ background: material.color }}
          />
          <DraftField
            key={id}
            value={name}
            label={t("inspector.name")}
            className="flex-1 text-[18px] font-bold"
            noteFor={(text) => (isNameTaken(text, id, parts) ? t("inspector.nameTaken") : null)}
            onCommit={rename}
          />
          <button
            aria-label={visibilityLabel}
            title={visibilityLabel}
            disabled={!canEdit}
            className={ICON_BUTTON}
            onClick={() => onSetVisibility(id, !isVisible)}
          >
            <VisibilityIcon size={18} aria-hidden="true" />
          </button>
          <button
            aria-label={t("inspector.help")}
            title={t("inspector.help")}
            aria-pressed={isHelpOn}
            className={ICON_BUTTON}
            onClick={() => {
              savePreference(HELP_PREFERENCE, isHelpOn ? "off" : "on");
              setIsHelpOn(!isHelpOn);
            }}
          >
            <CircleQuestionMark size={18} aria-hidden="true" />
          </button>
        </div>
        <p className="pt-1 pl-14 font-mono text-xs">{id}</p>
      </div>
      <MaterialSection
        partId={id}
        material={material}
        isHelpOn={isHelpOn}
        onPreview={(change) => onPreviewMaterial(id, change)}
        onCommit={onCommitMaterial}
        onChange={(change) => onChangeMaterial(id, change)}
      />
      <PlacementSection
        part={part}
        parts={parts}
        isHelpOn={isHelpOn}
        onPreview={(change) => transform.preview(id, change)}
        onCancel={transform.cancel}
        onRelease={transform.release}
        onCommit={(change) => transform.commit(id, change)}
        onPlaceOnFloor={() => onPlaceOnFloor(id)}
        onReset={() => onReset(id)}
        onSelect={onSelect}
      />
      <GeometrySection part={part} isHelpOn={isHelpOn} />
      <div className="mt-auto p-4">
        <button
          disabled={!canEdit}
          className="flex h-10 w-full items-center justify-center gap-2 rounded-lg border border-line font-semibold text-danger enabled:hover:bg-raised disabled:opacity-50"
          onClick={() => onDelete(id)}
        >
          <Trash2 size={18} aria-hidden="true" />
          {t("inspector.delete")}
        </button>
      </div>
    </>
  );
}

/** The right panel, which describes the selected part and changes it. */
export function InspectorPanel({
  part,
  ...rest
}: PartEdits & { part: ScenePart | undefined; parts: ScenePart[] }) {
  const { t } = useI18n();
  return (
    <aside
      aria-label={t("inspector.title")}
      className="flex min-h-0 flex-col overflow-y-auto border-t border-r border-line bg-panel text-muted lg:border-t-0 lg:border-r-0 lg:border-l"
    >
      {part ? (
        <PartInspector part={part} {...rest} />
      ) : (
        <p className="p-4">{t("inspector.empty")}</p>
      )}
    </aside>
  );
}
