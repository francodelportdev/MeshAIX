import { useCallback, useLayoutEffect, useMemo, useState, type ReactNode } from "react";
import { readPreference, savePreference } from "../preferences";
import { I18nContext } from "./I18nContext";
import { LANGUAGES, MESSAGES, matchLanguage, type Language, type MessageKey } from "./languages";

const PREFERENCE = "language";

/** Gives the texts of the app in the picked language, or in the one of the system. */
export function I18nProvider({ children }: { children: ReactNode }) {
  const [language, setLanguage] = useState<Language>(
    () => readPreference(PREFERENCE, LANGUAGES) ?? matchLanguage(navigator.language),
  );

  useLayoutEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  const pickLanguage = useCallback((picked: Language) => {
    savePreference(PREFERENCE, picked);
    setLanguage(picked);
  }, []);
  const value = useMemo(
    () => ({ language, pickLanguage, t: (key: MessageKey) => MESSAGES[language][key] }),
    [language, pickLanguage],
  );
  return <I18nContext value={value}>{children}</I18nContext>;
}
