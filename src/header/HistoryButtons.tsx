import { Redo2, Undo2, type LucideIcon } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import type { EditHistory } from "../viewer/useScene";

function HistoryButton({
  label,
  Icon,
  isEnabled,
  onClick,
}: {
  label: MessageKey;
  Icon: LucideIcon;
  isEnabled: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  return (
    <button
      aria-label={t(label)}
      title={t(label)}
      disabled={!isEnabled}
      className="grid size-11 shrink-0 place-items-center rounded-lg text-muted enabled:hover:bg-raised enabled:hover:text-text disabled:opacity-40"
      onClick={onClick}
    >
      <Icon size={18} aria-hidden="true" />
    </button>
  );
}

/** Undoes and redoes the changes of the model. */
export function HistoryButtons({ history }: { history: EditHistory }) {
  return (
    <div className="flex">
      <HistoryButton
        label="history.undo"
        Icon={Undo2}
        isEnabled={history.canUndo}
        onClick={history.undo}
      />
      <HistoryButton
        label="history.redo"
        Icon={Redo2}
        isEnabled={history.canRedo}
        onClick={history.redo}
      />
    </div>
  );
}
