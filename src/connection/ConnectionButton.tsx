import { Plug } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";

/** Shows the connection to use, and opens the window to change it. */
export function ConnectionButton({
  name,
  onClick,
}: {
  name: string | undefined;
  onClick: () => void;
}) {
  const { t } = useI18n();
  const label =
    name === undefined
      ? t("connection.connect")
      : t("connection.label").replace("{name}", () => name);
  return (
    <button
      aria-label={label}
      aria-haspopup="dialog"
      title={label}
      className="flex h-10 min-w-10 items-center justify-center gap-2 rounded-lg border border-line px-3 text-muted hover:bg-raised"
      onClick={onClick}
    >
      <Plug size={16} className="shrink-0" aria-hidden="true" />
      <span className="max-w-48 truncate max-lg:hidden">{name ?? label}</span>
    </button>
  );
}
