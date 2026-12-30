import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
import { Copy, Minus, Square, X, type LucideIcon } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";

function ControlButton({
  label,
  Icon,
  size,
  hoverColor = "hover:text-text",
  act,
}: {
  label: MessageKey;
  Icon: LucideIcon;
  size: number;
  hoverColor?: string;
  act: (appWindow: Window) => Promise<void>;
}) {
  const { t } = useI18n();
  return (
    <button
      aria-label={t(label)}
      title={t(label)}
      className={`grid size-11 place-items-center rounded-lg text-muted -outline-offset-2 hover:bg-raised ${hoverColor}`}
      onClick={() => {
        act(getCurrentWindow()).catch(console.error);
      }}
    >
      <Icon size={size} aria-hidden="true" />
    </button>
  );
}

/** Minimizes, maximizes and closes the window, in place of the bar of the system. */
export function WindowControls({ isMaximized }: { isMaximized: boolean }) {
  const { t } = useI18n();
  return (
    <div role="group" aria-label={t("window.label")} className="flex">
      <ControlButton
        label="window.minimize"
        Icon={Minus}
        size={18}
        act={(appWindow) => appWindow.minimize()}
      />
      <ControlButton
        label={isMaximized ? "window.restore" : "window.maximize"}
        Icon={isMaximized ? Copy : Square}
        size={isMaximized ? 16 : 14}
        act={(appWindow) => appWindow.toggleMaximize()}
      />
      <ControlButton
        label="window.close"
        Icon={X}
        size={18}
        hoverColor="hover:text-danger"
        act={(appWindow) => appWindow.close()}
      />
    </div>
  );
}
