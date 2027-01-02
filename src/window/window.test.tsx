// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Header } from "../header/Header";
import { I18nProvider } from "../i18n/I18nProvider";
import { fakeProject } from "../project/fakeProject";
import { useIsMaximized } from "./useIsMaximized";

const appWindow = vi.hoisted(() => ({
  isMaximized: vi.fn(),
  onResized: vi.fn(),
  minimize: vi.fn(),
  toggleMaximize: vi.fn(),
  close: vi.fn(),
}));

vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => appWindow }));

const HISTORY = { canUndo: false, canRedo: false, undo: vi.fn(), redo: vi.fn() };

const PROJECT = fakeProject();

function Bar() {
  return (
    <Header
      project={PROJECT}
      history={HISTORY}
      modelName={undefined}
      onConnect={vi.fn()}
      isMaximized={useIsMaximized()}
    />
  );
}

/** Renders the bar, and gives a way to maximize the window like the system does. */
async function openBar(): Promise<(isMaximized: boolean) => Promise<void>> {
  await act(async () => {
    render(
      <I18nProvider>
        <Bar />
      </I18nProvider>,
    );
    await Promise.resolve();
  });
  const [onResized] = appWindow.onResized.mock.calls[0] as [() => void];
  return async (isMaximized) => {
    appWindow.isMaximized.mockResolvedValue(isMaximized);
    await act(async () => {
      onResized();
      await Promise.resolve();
    });
  };
}

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  appWindow.isMaximized.mockResolvedValue(false);
  appWindow.onResized.mockResolvedValue(vi.fn());
  for (const action of [appWindow.minimize, appWindow.toggleMaximize, appWindow.close]) {
    action.mockResolvedValue(undefined);
  }
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

it("minimizes, maximizes and closes the window", async () => {
  await openBar();
  fireEvent.click(screen.getByRole("button", { name: "Minimize" }));
  fireEvent.click(screen.getByRole("button", { name: "Maximize" }));
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(appWindow.minimize).toHaveBeenCalledOnce();
  expect(appWindow.toggleMaximize).toHaveBeenCalledOnce();
  expect(appWindow.close).toHaveBeenCalledOnce();
});

it("offers to restore the window when the system maximizes it", async () => {
  const changeWindow = await openBar();
  await changeWindow(true);
  expect(screen.getByRole("button", { name: "Restore" })).toBeDefined();
  await changeWindow(false);
  expect(screen.getByRole("button", { name: "Maximize" })).toBeDefined();
});

it("leaves the buttons to the system on macOS", async () => {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh)");
  await openBar();
  expect(screen.queryByRole("group", { name: "Window" })).toBeNull();
});

it("moves the window from the bar, but not from the open menu", async () => {
  await openBar();
  expect(screen.getByRole("banner").getAttribute("data-tauri-drag-region")).toBe("deep");
  fireEvent.click(screen.getByRole("button", { name: "Boat" }));
  const menu = screen.getByRole("group", { name: "Examples" }).parentElement;
  expect(menu?.getAttribute("data-tauri-drag-region")).toBe("false");
});
