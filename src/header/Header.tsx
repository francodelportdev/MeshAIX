import { LanguagePicker } from "./LanguagePicker";
import { Logo } from "./Logo";
import { ThemeSwitch } from "./ThemeSwitch";

/** The top bar of the app. */
export function Header() {
  return (
    <header className="flex h-14 shrink-0 items-center gap-2 border-b border-line bg-panel px-4">
      <Logo />
      <h1 className="text-[17px] font-bold">MeshAIX</h1>
      <div className="ml-auto flex gap-2">
        <LanguagePicker />
        <ThemeSwitch />
      </div>
    </header>
  );
}
