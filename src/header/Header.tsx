import type { Example } from "../examples/examples";
import { Logo } from "./Logo";
import { ProjectMenu } from "./ProjectMenu";
import { ThemeSwitch } from "./ThemeSwitch";

/** The top bar of the app. */
export function Header({
  projectName,
  onOpenExample,
}: {
  projectName: string;
  onOpenExample: (example: Example) => void;
}) {
  return (
    <header className="flex h-14 shrink-0 items-center gap-2 border-b border-line bg-panel px-4">
      <Logo />
      <h1 className="text-[17px] font-bold">MeshAIX</h1>
      <ProjectMenu projectName={projectName} onOpenExample={onOpenExample} />
      <div className="ml-auto">
        <ThemeSwitch />
      </div>
    </header>
  );
}
