import { useEffect, useState } from "react";
import { isTyping } from "../layout/useShortcuts";
import type { HandleMode } from "./handles";

const MODE_KEYS = new Map<string, HandleMode>([
  ["w", "move"],
  ["e", "turn"],
  ["r", "scale"],
]);

/** Keeps what the handles do, and changes it with W, E and R while there are handles. */
export function useHandleMode(canEdit: boolean): [HandleMode, (mode: HandleMode) => void] {
  const [mode, setMode] = useState<HandleMode>("move");
  useEffect(() => {
    if (!canEdit) return;
    const handleKey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey || isTyping(event.target)) return;
      const next = MODE_KEYS.get(event.key.toLowerCase());
      if (next) setMode(next);
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [canEdit]);
  return [mode, setMode];
}
