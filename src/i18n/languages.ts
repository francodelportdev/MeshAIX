import en from "./en.json";
import es from "./es.json";

export type MessageKey = keyof typeof en;

export const LANGUAGES = ["en", "es"] as const;
export type Language = (typeof LANGUAGES)[number];

/** Each language in its own words, so anyone can find theirs. */
export const LANGUAGE_NAMES: Record<Language, string> = { en: "English", es: "Español" };

export const MESSAGES: Record<Language, Record<MessageKey, string>> = { en, es };

/** Picks the language for a system one, such as `es-AR`. English if there is no translation. */
export function matchLanguage(systemLanguage: string): Language {
  const [name] = systemLanguage.toLowerCase().split("-");
  return LANGUAGES.find((language) => language === name) ?? "en";
}
