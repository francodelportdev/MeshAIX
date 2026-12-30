import { describe, expect, it } from "vitest";
import { LANGUAGES, matchLanguage, MESSAGES } from "./languages";

describe("translations", () => {
  it.each(LANGUAGES)("has every text in %s", (language) => {
    const keys = LANGUAGES.flatMap((other) => Object.keys(MESSAGES[other]));
    const texts: Record<string, string> = MESSAGES[language];
    const missing = [...new Set(keys)].filter((key) => !texts[key]?.trim());
    expect(missing).toEqual([]);
  });

  it("uses the language of the system, or English", () => {
    expect(["es", "es-AR", "ES-mx", "en-GB", "pt-BR", "est"].map(matchLanguage)).toEqual([
      "es",
      "es",
      "es",
      "en",
      "en",
      "en",
    ]);
  });
});
