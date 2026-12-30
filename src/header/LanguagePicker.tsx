import { useI18n } from "../i18n/I18nContext";
import { LANGUAGE_NAMES, LANGUAGES } from "../i18n/languages";

/** Changes the language of the app. */
export function LanguagePicker() {
  const { language, pickLanguage, t } = useI18n();
  return (
    <select
      aria-label={t("language.label")}
      className="h-10 rounded-lg border border-line bg-bg px-3"
      value={language}
      onChange={(event) => {
        const picked = LANGUAGES.find((option) => option === event.target.value);
        if (picked) pickLanguage(picked);
      }}
    >
      {LANGUAGES.map((option) => (
        <option key={option} value={option} lang={option}>
          {LANGUAGE_NAMES[option]}
        </option>
      ))}
    </select>
  );
}
