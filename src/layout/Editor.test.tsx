// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { StrictMode, type ComponentProps } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import type { ChangedParts, PartSummary } from "../viewer/scene";
import type { Viewer } from "../viewer/Viewer";
import { Editor } from "./Editor";

interface Payload {
  request: string;
  names: Record<string, string>;
  outcome: { answer: (outcome: { Ok: ChangedParts } | { Err: string }) => void };
}

const engine = vi.hoisted(() => ({ invoke: vi.fn(), isBroken: false, models: 0 }));

vi.mock("../viewer/Viewer", () => ({
  Viewer: ({ parts, openedModels, onSelect }: ComponentProps<typeof Viewer>) => (
    <button data-testid="viewer" onClick={() => onSelect(parts[3].id)}>
      {openedModels}
    </button>
  ),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: engine.invoke,
  Channel: class {
    constructor(readonly answer: unknown) {}
  },
}));

/** Answers like the engine, with the translated names and an empty mesh. */
function answer(_command: string, { request, names, outcome }: Payload): Promise<unknown> {
  if (engine.isBroken) {
    outcome.answer({ Err: "parts[0]: broken" });
    return Promise.resolve();
  }
  const { parts } = JSON.parse(request) as { parts: { name: string }[] };
  engine.models += 1;
  const summaries = parts.map(
    ({ name }, index) =>
      ({
        part_id: `part_${engine.models}_${index}`,
        name: names[name] ?? name,
        mesh_id: 1,
      }) as PartSummary,
  );
  outcome.answer({ Ok: { parts: summaries } as ChangedParts });
  return Promise.resolve();
}

vi.mock("../window/useIsMaximized", () => ({ useIsMaximized: () => false }));
vi.mock("../viewer/maix", () => ({ decodeMaix: () => ({}) }));
vi.mock("../viewer/meshGeometry", () => ({ createMeshGeometry: () => ({ dispose: vi.fn() }) }));

function openRequests(): unknown[] {
  return engine.invoke.mock.calls.filter(([command]) => command === "open_parts");
}

function openEditor(): void {
  render(
    <StrictMode>
      <I18nProvider>
        <Editor />
      </I18nProvider>
    </StrictMode>,
  );
}

describe("editor", () => {
  beforeEach(() => {
    localStorage.clear();
    engine.isBroken = false;
    engine.invoke.mockReset().mockImplementation((command: string, payload: Payload) => {
      if (command === "part_mesh") return Promise.resolve(new ArrayBuffer(1));
      return answer(command, payload);
    });
    vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
    vi.spyOn(navigator, "language", "get").mockReturnValue("es-AR");
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("starts with an example in the language of the user", async () => {
    openEditor();
    await screen.findByRole("button", { name: "Cofre del tesoro" });
    expect(screen.getByText("Tapa")).toBeDefined();
    expect(openRequests()).toHaveLength(1);
  });

  it("opens another example from the menu", async () => {
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Cofre del tesoro" }));
    fireEvent.click(screen.getByRole("button", { name: "Espada" }));
    await screen.findByText("Empuñadura");
    expect(screen.queryByText("Tapa")).toBeNull();
    expect(screen.queryByRole("group", { name: "Ejemplos" })).toBeNull();
  });

  it("translates the open example when the language changes", async () => {
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Cofre del tesoro" }));
    fireEvent.click(screen.getByRole("button", { name: "Espada" }));
    fireEvent.click(await screen.findByRole("button", { name: "Espada" }));
    fireEvent.click(screen.getByRole("button", { name: "English" }));
    await screen.findByRole("button", { name: "Sword" });
    expect(screen.getByText("Grip")).toBeDefined();
    expect(screen.queryByText("Empuñadura")).toBeNull();
    expect(openRequests()).toHaveLength(3);
  });

  it("keeps the view and the selected part when the language changes", async () => {
    openEditor();
    const project = await screen.findByRole("button", { name: "Cofre del tesoro" });
    expect(screen.getByText("Haz clic en una pieza del modelo para seleccionarla.")).toBeDefined();
    fireEvent.click(screen.getByTestId("viewer"));
    expect(screen.getByRole("heading", { name: "Tapa" })).toBeDefined();
    fireEvent.click(project);
    fireEvent.click(screen.getByRole("button", { name: "English" }));
    expect(await screen.findByRole("heading", { name: "Lid" })).toBeDefined();
    expect(screen.getByTestId("viewer").textContent).toBe("1");
  });

  it("frames another model and selects nothing in it", async () => {
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Cofre del tesoro" }));
    fireEvent.click(screen.getByTestId("viewer"));
    fireEvent.click(screen.getByRole("button", { name: "Espada" }));
    await screen.findByText("Empuñadura");
    expect(screen.getByTestId("viewer").textContent).toBe("2");
    expect(screen.getByText("Haz clic en una pieza del modelo para seleccionarla.")).toBeDefined();
  });

  it("translates the example picked last, although it was still opening", async () => {
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Cofre del tesoro" }));
    fireEvent.click(screen.getByRole("button", { name: "Espada" }));
    fireEvent.click(screen.getByRole("button", { name: "Cofre del tesoro" }));
    fireEvent.click(screen.getByRole("button", { name: "English" }));
    await screen.findByRole("button", { name: "Sword" });
    expect(screen.getByText("Grip")).toBeDefined();
  });

  it("closes the menu with Escape and gives the focus back", async () => {
    openEditor();
    const project = await screen.findByRole("button", { name: "Cofre del tesoro" });
    fireEvent.click(project);
    fireEvent.keyDown(screen.getByRole("button", { name: "Espada" }), { key: "Escape" });
    expect(project.ariaExpanded).toBe("false");
    expect(document.activeElement).toBe(project);
  });

  it("explains a failure and keeps the open project", async () => {
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Cofre del tesoro" }));
    engine.isBroken = true;
    act(() => screen.getByRole("button", { name: "Espada" }).click());
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("No se pudo"));
    expect(screen.getByText("parts[0]: broken")).toBeDefined();
    expect(screen.getByRole("button", { name: "Cofre del tesoro" })).toBeDefined();
    expect(screen.getByText("Tapa")).toBeDefined();
  });
});
