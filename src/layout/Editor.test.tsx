// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { StrictMode, type ComponentProps } from "react";
import { BufferGeometry } from "three";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import type { PartSummary } from "../viewer/scene";
import type { Viewer } from "../viewer/Viewer";
import { Editor } from "./Editor";

interface Payload {
  request: string;
  names: Record<string, string>;
  outcome: {
    answer: (outcome: { Ok: object } | { Err: { code: string; detail: string } }) => void;
  };
}

const engine = vi.hoisted(() => ({ invoke: vi.fn(), isBroken: false, models: 0, isEdited: false }));

vi.mock("../viewer/Viewer", () => ({
  Viewer: ({ transform: { parts }, openedModels, onSelect }: ComponentProps<typeof Viewer>) => (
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
function answer(command: string, { request, names, outcome }: Payload): Promise<unknown> {
  if (engine.isBroken) {
    outcome.answer({ Err: { code: "invalid_shape", detail: "parts[0]: broken" } });
    return Promise.resolve();
  }
  if (command !== "open_parts") {
    outcome.answer({ Ok: { parts: [], order: [], can_undo: false, can_redo: true } });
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
        bounds: { min: [0, 0, 0] },
        pose: { position: [0, 0, 0], rotation: [0, 0, 0], scale: 1 },
        own_rotation: [0, 0, 0],
        own_scale: 1,
        follows: null,
        visible: true,
        material: {},
      }) as PartSummary,
  );
  const order = summaries.map((part) => part.part_id);
  outcome.answer({
    Ok: { parts: summaries, order, can_undo: engine.isEdited, can_redo: false },
  });
  return Promise.resolve();
}

vi.mock("../window/useIsMaximized", () => ({ useIsMaximized: () => false }));
vi.mock("../viewer/maix", () => ({ decodeMaix: () => ({}) }));
vi.mock("../viewer/meshGeometry", () => ({ createMeshGeometry: () => new BufferGeometry() }));

function requests(name: string): unknown[] {
  return engine.invoke.mock.calls.filter(([command]) => command === name);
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
    Element.prototype.scrollIntoView = vi.fn();
    localStorage.clear();
    engine.isBroken = false;
    engine.isEdited = false;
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
    expect(requests("open_parts")).toHaveLength(1);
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
    expect(requests("open_parts")).toHaveLength(3);
  });

  it("keeps the view and the selected part when the language changes", async () => {
    openEditor();
    const project = await screen.findByRole("button", { name: "Cofre del tesoro" });
    expect(screen.getByText("Haz clic en una pieza del modelo para seleccionarla.")).toBeDefined();
    fireEvent.click(screen.getByTestId("viewer"));
    expect(screen.getByDisplayValue("Tapa")).toBeDefined();
    fireEvent.click(project);
    fireEvent.click(screen.getByRole("button", { name: "English" }));
    expect(await screen.findByDisplayValue("Lid")).toBeDefined();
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

  it("does not rename the parts of an example that was edited", async () => {
    engine.isEdited = true;
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Cofre del tesoro" }));
    fireEvent.click(screen.getByRole("button", { name: "English" }));
    expect(screen.getByRole("heading", { name: "Parts" })).toBeDefined();
    expect(screen.getByText("Tapa")).toBeDefined();
    expect(requests("open_parts")).toHaveLength(1);
  });

  it("marks in the list the part picked in the viewer, and the other way around", async () => {
    openEditor();
    const lid = await screen.findByTitle("Tapa");
    fireEvent.click(screen.getByTestId("viewer"));
    expect(lid.ariaCurrent).toBe("true");
    fireEvent.click(screen.getByTitle("Cuerpo"));
    expect(lid.ariaCurrent).toBe("false");
    expect(screen.getByDisplayValue("Cuerpo")).toBeDefined();
  });

  it("hides a part with a change of the model", async () => {
    openEditor();
    fireEvent.click(await screen.findByRole("button", { name: "Ocultar: Tapa" }));
    expect(engine.invoke).toHaveBeenLastCalledWith(
      "edit_scene",
      expect.objectContaining({
        edit: "set_visibility",
        request: JSON.stringify({ part_id: `part_${engine.models}_3`, visible: false }),
      }),
    );
  });

  it("undoes and redoes with the keyboard and the buttons", async () => {
    engine.isEdited = true;
    openEditor();
    await screen.findByRole("button", { name: "Cofre del tesoro" });
    const [undo, redo] = ["Deshacer", "Rehacer"].map((name) =>
      screen.getByRole<HTMLButtonElement>("button", { name }),
    );
    expect([undo.disabled, redo.disabled]).toEqual([false, true]);
    fireEvent.click(undo);
    await waitFor(() => expect([undo.disabled, redo.disabled]).toEqual([true, false]));
    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
    fireEvent.keyDown(document.body, { key: "Z", ctrlKey: true, shiftKey: true });
    expect(requests("undo")).toHaveLength(2);
    expect(requests("redo")).toHaveLength(1);
  });

  it("deletes the selected part with the Delete key, once for each press", async () => {
    openEditor();
    await screen.findByTitle("Tapa");
    fireEvent.keyDown(document.body, { key: "Delete" });
    expect(requests("edit_scene")).toHaveLength(0);
    fireEvent.click(screen.getByTestId("viewer"));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Nombre" }), { key: "Delete" });
    fireEvent.keyDown(document.body, { key: "Delete", repeat: true });
    expect(requests("edit_scene")).toHaveLength(0);
    fireEvent.keyDown(screen.getByRole("slider", { name: "Rugosidad" }), { key: "Delete" });
    expect(engine.invoke).toHaveBeenLastCalledWith(
      "edit_scene",
      expect.objectContaining({
        edit: "delete_part",
        request: JSON.stringify({ part_id: `part_${engine.models}_3` }),
      }),
    );
  });

  it("leaves the shortcuts to a field while the user types", async () => {
    openEditor();
    await screen.findByRole("button", { name: "Cofre del tesoro" });
    const field = document.body.appendChild(document.createElement("input"));
    fireEvent.keyDown(field, { key: "z", ctrlKey: true });
    field.remove();
    expect(requests("undo")).toHaveLength(0);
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
