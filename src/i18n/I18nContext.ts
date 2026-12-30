import { createContext, use } from "react";
import type { Language, MessageKey } from "./languages";

interface I18n {
  language: Language;
  /** Changes the language and remembers it. */
  pickLanguage: (language: Language) => void;
  /** Gives a text in the current language. */
  t: (key: MessageKey) => string;
}

export const I18nContext = createContext<I18n | null>(null);

/** Gives the texts and the language of the app. */
export function useI18n(): I18n {
  const i18n = use(I18nContext);
  if (!i18n) throw new Error("useI18n only works inside I18nProvider");
  return i18n;
}
