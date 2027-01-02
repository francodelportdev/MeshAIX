import { ConnectionButton } from "../connection/ConnectionButton";
import { ProjectStatus } from "../project/ProjectStatus";
import type { Project } from "../project/useProject";
import type { EditHistory } from "../viewer/useScene";
import { hasNativeButtons } from "../window/platform";
import { WindowControls } from "../window/WindowControls";
import { HistoryButtons } from "./HistoryButtons";
import { Logo } from "./Logo";
import { ProjectMenu } from "./ProjectMenu";
import { ThemeSwitch } from "./ThemeSwitch";

/** The top bar of the app, which also moves the window. */
export function Header({
  project,
  history,
  modelName,
  onConnect,
  isMaximized,
}: {
  project: Project;
  history: EditHistory;
  /** The connection to use, if there is one. */
  modelName: string | undefined;
  onConnect: () => void;
  isMaximized: boolean;
}) {
  return (
    <header
      data-tauri-drag-region="deep"
      className={`flex h-14 shrink-0 items-center gap-2 border-b border-line bg-panel select-none ${hasNativeButtons() ? "pr-4 pl-24" : "pr-1.5 pl-4"}`}
    >
      <Logo />
      <h1 className="text-[17px] font-bold">MeshAIX</h1>
      <ProjectMenu project={project} />
      <ProjectStatus kept={project.status.kept} onExplain={() => project.showProblem(true)} />
      <HistoryButtons history={history} />
      <div className="ml-auto flex items-center gap-2">
        <ConnectionButton name={modelName} onClick={onConnect} />
        <ThemeSwitch />
        {!hasNativeButtons() && <WindowControls isMaximized={isMaximized} />}
      </div>
    </header>
  );
}
