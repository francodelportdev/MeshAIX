import { useEffect } from "react";
import { isMac } from "../window/platform";

/** Tells whether the keys are for a field, and not for shortcuts. */
export function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.matches("input:not([type=range]), textarea, select"))
  );
}

function isDeleteKey({ key, metaKey }: KeyboardEvent): boolean {
  // Mac keyboards write Delete on the key that is Backspace elsewhere.
  return key === "Delete" || (isMac() && metaKey && key === "Backspace");
}

/** Undoes with Ctrl+Z, redoes with Ctrl+Shift+Z and deletes with Delete. On macOS, with Cmd. */
export function useShortcuts({
  undo,
  redo,
  deleteSelected,
}: {
  undo: () => void;
  redo: () => void;
  deleteSelected: () => void;
}): void {
  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      if (event.altKey || isTyping(event.target)) return;
      if (isDeleteKey(event)) {
        event.preventDefault();
        // Holding the key would delete the whole model.
        if (!event.repeat) deleteSelected();
        return;
      }
      const hasModifier = isMac() ? event.metaKey : event.ctrlKey;
      if (!hasModifier) return;
      if (event.key.toLowerCase() !== "z") return;
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [undo, redo, deleteSelected]);
}
