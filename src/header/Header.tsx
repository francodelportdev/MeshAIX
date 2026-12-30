import type { Example } from "../examples/examples";
import type { EditHistory } from "../viewer/useScene";
import { hasNativeButtons } from "../window/platform";
import { WindowControls } from "../window/WindowControls";
import { HistoryButtons } from "./HistoryButtons";
import { Logo } from "./Logo";
import { ProjectMenu } from "./ProjectMenu";
import { ThemeSwitch } from "./ThemeSwitch";

/** The top bar of the app, which also moves the window. */
export function Header({
  projectName,
  history,
  isMaximized,
  onOpenExample,
}: {
  projectName: string;
  history: EditHistory;
  isMaximized: boolean;
  onOpenExample: (example: Example) => void;
}) {
  return (
    <header
      data-tauri-drag-region="deep"
      className={`flex h-14 shrink-0 items-center gap-2 border-b border-line bg-panel select-none ${hasNativeButtons() ? "pr-4 pl-24" : "pr-1.5 pl-4"}`}
    >
      <Logo />
      <h1 className="text-[17px] font-bold">MeshAIX</h1>
      <ProjectMenu projectName={projectName} onOpenExample={onOpenExample} />
      <HistoryButtons history={history} />
      <div className="ml-auto flex items-center gap-2">
        <ThemeSwitch />
        {!hasNativeButtons() && <WindowControls isMaximized={isMaximized} />}
      </div>
    </header>
  );
}
