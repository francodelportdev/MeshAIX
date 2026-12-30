import type { Example } from "../examples/examples";
import { hasNativeButtons } from "../window/platform";
import { WindowControls } from "../window/WindowControls";
import { Logo } from "./Logo";
import { ProjectMenu } from "./ProjectMenu";
import { ThemeSwitch } from "./ThemeSwitch";

/** The top bar of the app, which also moves the window. */
export function Header({
  projectName,
  isMaximized,
  onOpenExample,
}: {
  projectName: string;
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
      <div className="ml-auto flex items-center gap-2">
        <ThemeSwitch />
        {!hasNativeButtons() && <WindowControls isMaximized={isMaximized} />}
      </div>
    </header>
  );
}
