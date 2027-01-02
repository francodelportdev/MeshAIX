/** Reads what the user picked before, if it is still one of the options. */
export function readPreference<T extends string>(name: string, options: readonly T[]): T | null {
  const saved = localStorage.getItem(name);
  return options.find((option) => option === saved) ?? null;
}

/** Reads a number that was saved before, if there is one. */
export function readNumber(name: string): number | null {
  const saved = Number(localStorage.getItem(name) || NaN);
  return Number.isFinite(saved) ? saved : null;
}

/** Remembers what the user picked for the next time the app opens. */
export function savePreference(name: string, value: string): void {
  localStorage.setItem(name, value);
}
