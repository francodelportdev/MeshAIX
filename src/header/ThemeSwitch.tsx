import { Moon, Sun, type LucideIcon } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import { useTheme, type Theme } from "../theme/useTheme";

const OPTIONS: { theme: Theme; label: MessageKey; Icon: LucideIcon }[] = [
  { theme: "light", label: "theme.light", Icon: Sun },
  { theme: "dark", label: "theme.dark", Icon: Moon },
];

/** Changes between the light and the dark theme. */
export function ThemeSwitch() {
  const { theme, pickTheme } = useTheme();
  const { t } = useI18n();
  return (
    <div
      role="group"
      aria-label={t("theme.label")}
      className="flex h-10 overflow-hidden rounded-lg border border-line"
    >
      {OPTIONS.map(({ theme: option, label, Icon }) => (
        <button
          key={option}
          aria-pressed={option === theme}
          title={t(label)}
          className="flex items-center gap-2 px-3 text-muted -outline-offset-2 aria-pressed:bg-accent-soft aria-pressed:text-text"
          onClick={() => pickTheme(option)}
        >
          <Icon size={16} aria-hidden="true" />
          <span className="max-lg:sr-only">{t(label)}</span>
        </button>
      ))}
    </div>
  );
}
