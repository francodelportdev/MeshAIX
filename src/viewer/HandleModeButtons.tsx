import { Move, RotateCw, Scaling, type LucideIcon } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import { HANDLE_MODES, type HandleMode } from "./handles";
import { ViewButton } from "./ViewButtons";

const BUTTONS: Record<HandleMode, { label: MessageKey; shortcut: string; Icon: LucideIcon }> = {
  move: { label: "handles.move", shortcut: "W", Icon: Move },
  turn: { label: "handles.turn", shortcut: "E", Icon: RotateCw },
  scale: { label: "handles.scale", shortcut: "R", Icon: Scaling },
};

/** Chooses what the handles of the selected part do. */
export function HandleModeButtons({
  mode,
  onChange,
}: {
  mode: HandleMode;
  onChange: (mode: HandleMode) => void;
}) {
  const { t } = useI18n();
  return (
    <div
      role="group"
      aria-label={t("handles.label")}
      className="absolute top-[72px] left-3 flex flex-col gap-1.5"
    >
      {HANDLE_MODES.map((option) => (
        <ViewButton
          key={option}
          {...BUTTONS[option]}
          isPressed={option === mode}
          onClick={() => onChange(option)}
        />
      ))}
    </div>
  );
}
