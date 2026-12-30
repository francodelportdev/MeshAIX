import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";

/** Follows whether the window is maximized, also when the system changes it. */
export function useIsMaximized(): boolean {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    const appWindow = getCurrentWindow();
    const update = () => {
      appWindow.isMaximized().then(setIsMaximized, console.error);
    };
    update();
    const unlisten = appWindow.onResized(update);
    unlisten.catch(console.error);
    return () => {
      unlisten.then((stop) => stop(), console.error);
    };
  }, []);

  return isMaximized;
}
