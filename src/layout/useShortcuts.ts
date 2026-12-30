import { useEffect } from "react";
import { isMac } from "../window/platform";

function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.matches("input, textarea, select"))
  );
}

/** Undoes with Ctrl+Z and redoes with Ctrl+Shift+Z, or with Cmd on macOS. */
export function useShortcuts({ undo, redo }: { undo: () => void; redo: () => void }): void {
  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      const hasModifier = isMac() ? event.metaKey : event.ctrlKey;
      if (!hasModifier || event.altKey || isTyping(event.target)) return;
      if (event.key.toLowerCase() !== "z") return;
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [undo, redo]);
}
