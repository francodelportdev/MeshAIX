import { useEffect } from "react";
import { isMac } from "../window/platform";

/** Tells whether something takes the text that the user types. */
export function isField(target: EventTarget | null): target is HTMLElement {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.matches("input:not([type=range]), textarea, select"))
  );
}

function isDialogOpen(): boolean {
  return document.querySelector("dialog[open]") !== null;
}

/** Tells whether the field is the one of the chat, with nothing written since the last message. */
function leavesUndo(target: EventTarget | null): boolean {
  return isField(target) && target.dataset.undoesModel !== undefined && !isDialogOpen();
}

/** Tells whether the keys are for a field or a dialog, and not for shortcuts. */
export function isTyping(target: EventTarget | null): boolean {
  return isDialogOpen() || isField(target);
}

/** Makes a field change the model with what it has, as when the user leaves it. */
function confirmField(target: EventTarget | null): void {
  if (!isField(target)) return;
  target.blur();
  // The user was typing there, and may go on.
  target.focus({ preventScroll: true });
}

function isDeleteKey({ key, metaKey }: KeyboardEvent): boolean {
  // Mac keyboards write Delete on the key that is Backspace elsewhere.
  return key === "Delete" || (isMac() && metaKey && key === "Backspace");
}

/**
 * Undoes with Ctrl+Z, redoes with Ctrl+Shift+Z, saves with Ctrl+S, opens with Ctrl+O and deletes
 * with Delete. On macOS, with Cmd. While the user types in a field, or if the model cannot be
 * edited, only saving and opening work. In the field of the chat, undoing works after sending.
 */
export function useShortcuts({
  canEdit,
  undo,
  redo,
  deleteSelected,
  save,
  open,
}: {
  canEdit: boolean;
  undo: () => void;
  redo: () => void;
  deleteSelected: () => void;
  save: () => void;
  open: () => void;
}): void {
  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      // This key belongs to an input method, such as a Japanese one.
      if (event.altKey || event.isComposing) return;
      const key = event.key.toLowerCase();
      const hasModifier = isMac() ? event.metaKey : event.ctrlKey;
      // The web view would select the texts of the whole app.
      if (hasModifier && key === "a" && !isField(event.target)) event.preventDefault();
      const fileAction = { s: save, o: open }[key];
      if (hasModifier && !event.shiftKey && fileAction) {
        // Also when it does nothing, because the web view may have its own shortcut.
        event.preventDefault();
        // A held key would ask for the same file many times.
        if (event.repeat || isDialogOpen()) return;
        confirmField(event.target);
        fileAction();
        return;
      }
      const isUndo = hasModifier && key === "z";
      if (!canEdit) return;
      if (isTyping(event.target) && !(isUndo && leavesUndo(event.target))) return;
      if (isDeleteKey(event)) {
        event.preventDefault();
        // Holding the key would delete the whole model.
        if (!event.repeat) deleteSelected();
        return;
      }
      if (!isUndo) return;
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [canEdit, undo, redo, deleteSelected, save, open]);
}
