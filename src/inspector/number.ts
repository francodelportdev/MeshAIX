import type { Language } from "../i18n/languages";

/** Rounds to some decimals, the same way on both sides of zero. Adding zero turns -0 into 0. */
export function roundTo(value: number, decimals: number): number {
  // Without this step, 0.2625 is stored a bit lower and would round down.
  const units = Number((Math.abs(value) * 10 ** decimals).toPrecision(12));
  return (Math.sign(value) * Math.round(units)) / 10 ** decimals + 0;
}

/** Writes a number to read, rounded and with the decimal sign of the language. */
export function formatNumber(value: number, decimals: number, language: Language): string {
  return roundTo(value, decimals).toLocaleString(language, {
    maximumFractionDigits: decimals,
    useGrouping: false,
  });
}

/** Reads a number that someone typed, with a decimal comma or point. Null if it is not one. */
export function parseNumber(text: string): number | null {
  const plain = text.trim().replace(",", ".").replace("−", "-");
  return /^[+-]?(\d+\.?\d*|\.\d+)$/.test(plain) ? Number(plain) : null;
}
