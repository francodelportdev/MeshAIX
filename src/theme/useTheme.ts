import { useCallback, useLayoutEffect, useState, useSyncExternalStore } from "react";
import { readPreference, savePreference } from "../preferences";

export const THEMES = ["light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

const PREFERENCE = "theme";
const DARK_QUERY = "(prefers-color-scheme: dark)";

function systemTheme(): Theme {
  return window.matchMedia(DARK_QUERY).matches ? "dark" : "light";
}

function subscribeToSystem(onChange: () => void): () => void {
  const query = window.matchMedia(DARK_QUERY);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}

/** Follows the theme of the system until the user picks one. */
export function useTheme(): { theme: Theme; pickTheme: (theme: Theme) => void } {
  const system = useSyncExternalStore(subscribeToSystem, systemTheme);
  const [picked, setPicked] = useState(() => readPreference(PREFERENCE, THEMES));
  const theme = picked ?? system;

  // A layout effect runs before the first paint, so the wrong theme never shows.
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const pickTheme = useCallback((value: Theme) => {
    savePreference(PREFERENCE, value);
    setPicked(value);
  }, []);
  return { theme, pickTheme };
}
