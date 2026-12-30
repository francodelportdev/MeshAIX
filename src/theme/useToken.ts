import { useSyncExternalStore } from "react";

function subscribeToTheme(onChange: () => void): () => void {
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, { attributeFilter: ["data-theme"] });
  return () => observer.disconnect();
}

/** Gives the color of a token to the 3D view, which cannot read CSS variables. */
export function useToken(name: `--${string}`): string {
  return useSyncExternalStore(subscribeToTheme, () =>
    getComputedStyle(document.documentElement).getPropertyValue(name).trim(),
  );
}
