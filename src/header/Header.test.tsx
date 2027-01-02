// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import { fakeProject } from "../project/fakeProject";
import { Header } from "./Header";

/** Imitates the theme of the system, which jsdom does not have. */
function fakeSystemTheme(isDark: boolean): (isDark: boolean) => void {
  const query = Object.assign(new EventTarget(), { matches: isDark });
  vi.stubGlobal("matchMedia", () => query);
  return (next) => {
    query.matches = next;
    query.dispatchEvent(new Event("change"));
  };
}

const HISTORY = { canUndo: false, canRedo: false, undo: vi.fn(), redo: vi.fn() };

function open(): void {
  cleanup();
  render(
    <I18nProvider>
      <Header
        project={fakeProject()}
        history={HISTORY}
        modelName={undefined}
        onConnect={vi.fn()}
        isMaximized={false}
      />
    </I18nProvider>,
  );
}

const root = document.documentElement;

describe("header", () => {
  beforeEach(() => {
    localStorage.clear();
    fakeSystemTheme(true);
    vi.spyOn(navigator, "language", "get").mockReturnValue("es-AR");
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("starts with the theme and the language of the system", () => {
    open();
    expect(root.dataset.theme).toBe("dark");
    expect(root.lang).toBe("es");
    expect(screen.getByRole("button", { name: "Oscuro" }).ariaPressed).toBe("true");
  });

  it("follows the theme of the system until one is picked", () => {
    const changeSystem = fakeSystemTheme(true);
    open();
    act(() => changeSystem(false));
    expect(root.dataset.theme).toBe("light");
    fireEvent.click(screen.getByRole("button", { name: "Oscuro" }));
    act(() => changeSystem(true));
    act(() => changeSystem(false));
    expect(root.dataset.theme).toBe("dark");
  });

  it("changes the language at once and remembers both choices", () => {
    open();
    fireEvent.click(screen.getByRole("button", { name: "Claro" }));
    fireEvent.click(screen.getByRole("button", { name: "Boat" }));
    fireEvent.click(screen.getByRole("button", { name: "English" }));
    expect(screen.getByRole("button", { name: "Light" }).ariaPressed).toBe("true");

    open();
    expect(root.dataset.theme).toBe("light");
    expect(root.lang).toBe("en");
  });

  it("ignores a saved choice that no longer exists", () => {
    localStorage.setItem("theme", "sepia");
    localStorage.setItem("language", "xx");
    open();
    expect(root.dataset.theme).toBe("dark");
    expect(root.lang).toBe("es");
  });
});
