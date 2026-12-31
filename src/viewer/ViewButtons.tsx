import { Rotate3d, Scan, ZoomIn, ZoomOut, type LucideIcon } from "lucide-react";
import type { RefObject } from "react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import type { Navigation } from "./navigation";

/** A button over the 3D view. */
export function ViewButton({
  label,
  shortcut,
  Icon,
  isPressed,
  onClick,
}: {
  label: MessageKey;
  shortcut?: string;
  Icon: LucideIcon;
  /** Only for the buttons that stay on. */
  isPressed?: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  return (
    <button
      aria-label={t(label)}
      aria-pressed={isPressed}
      aria-keyshortcuts={shortcut}
      title={shortcut ? `${t(label)} (${shortcut})` : t(label)}
      className="grid size-11 place-items-center rounded-lg border border-line bg-panel text-muted hover:text-text aria-pressed:border-accent aria-pressed:bg-accent-soft aria-pressed:text-text"
      onClick={onClick}
    >
      <Icon size={18} aria-hidden="true" />
    </button>
  );
}

/** Moves the camera without the mouse. */
export function ViewButtons({
  navigationRef,
  isRotating,
  onToggleRotation,
}: {
  navigationRef: RefObject<Navigation | null>;
  isRotating: boolean;
  onToggleRotation: () => void;
}) {
  const { t } = useI18n();
  return (
    <div
      role="group"
      aria-label={t("viewer.label")}
      className="absolute top-3 right-3 flex gap-1.5"
    >
      <ViewButton
        label="viewer.zoomIn"
        Icon={ZoomIn}
        onClick={() => navigationRef.current?.zoomIn()}
      />
      <ViewButton
        label="viewer.zoomOut"
        Icon={ZoomOut}
        onClick={() => navigationRef.current?.zoomOut()}
      />
      <ViewButton label="viewer.fit" Icon={Scan} onClick={() => navigationRef.current?.fitView()} />
      <ViewButton
        label="viewer.autoRotate"
        Icon={Rotate3d}
        isPressed={isRotating}
        onClick={onToggleRotation}
      />
    </div>
  );
}
