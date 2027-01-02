import { isField } from "../layout/useShortcuts";

/** Hides the menu of the web view, which is the one of a browser. Fields keep theirs, to paste. */
export function hideBrowserMenu(): void {
  window.addEventListener("contextmenu", (event) => {
    if (!isField(event.target)) event.preventDefault();
  });
}
