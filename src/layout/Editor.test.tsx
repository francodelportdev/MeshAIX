// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { StrictMode, type ComponentProps } from "react";
import { BufferGeometry } from "three";
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import type { Draft, ProjectStatus } from "../project/useProject";
import type { ModelUpdate } from "../viewer/modelFeed";
import type { PartSummary } from "../viewer/scene";
import type { Viewer } from "../viewer/Viewer";
import { Editor } from "./Editor";

interface Payload {
  model: { request: string; names: Record<string, string>; name: string };
  updates: { answer: (update: object) => void };
  outcome: {
    answer: (outcome: { Ok: number } | { Err: { code: string; detail: string } }) => void;
  };
}

interface Engine {
  invoke: Mock<(command: string, payload: Payload) => Promise<unknown>>;
  isBroken: boolean;
  models: number;
  version: number;
  /** What a page that loads gets first. */
  openParts: PartSummary[];
  /** Sends a change of the model to the page. */
  show: (update: ModelUpdate) => void;
  isAgentWorking: boolean;
  isEdited: boolean;
  wouldLose: boolean;
  draft: Draft | null;
  /** What opening a project fails with, once for each. */
  refusals: string[];
  /** Sends a status like the part of the app that saves. */
  tell: (changes: Partial<ProjectStatus>) => void;
  /** Sends a change of the conversation to the page. */
  tellChat: (update: object) => void;
  connections: { chosen: string | null; connections: { id: string; name: string }[] };
  /** Asks to close the window. */
  close: () => void;
}

const engine = vi.hoisted((): Engine => ({
  invoke: vi.fn(),
  isBroken: false,
  models: 0,
  version: 0,
  openParts: [],
  show: () => {},
  isAgentWorking: false,
  isEdited: false,
  wouldLose: false,
  draft: null,
  refusals: [],
  tell: () => {},
  tellChat: () => {},
  connections: { chosen: null, connections: [] },
  close: () => {},
}));

const NO_FILE: ProjectStatus = {
  name: null,
  has_file: false,
  kept: "untouched",
  problem: null,
  recent: [],
};

vi.mock("../viewer/Viewer", () => ({
  Viewer: ({ transform, openedModels, onSelect }: ComponentProps<typeof Viewer>) => {
    const { id } = transform.parts[3] ?? {};
    return (
      <button
        data-testid="viewer"
        onClick={() => onSelect(id)}
        onDrag={() => transform.preview(id, { scale: 150 })}
        onDragEnd={transform.release}
      >
        {openedModels}
      </button>
    );
  },
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: engine.invoke,
  Channel: class {
    constructor(readonly answer: unknown) {}
  },
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: (_event: string, close: () => void) => {
    engine.close = close;
    return Promise.resolve(() => {});
  },
}));

/** Answers like the part of the app that saves, or nothing if the request is for the engine. */
function answerAboutProject(command: string, payload?: Payload): Promise<unknown> | null {
  switch (command) {
    case "watch_project": {
      let status = NO_FILE;
      engine.tell = (changes) => {
        status = { ...status, ...changes };
        payload?.updates.answer(status);
      };
      return Promise.resolve();
    }
    case "would_lose_changes":
      return Promise.resolve({
        is_agent_working: engine.isAgentWorking,
        is_lost: engine.wouldLose,
        since: 7,
      });
    case "list_connections":
      return Promise.resolve(engine.connections);
    case "watch_chat":
      engine.tellChat = (update) => payload?.updates.answer(update);
      return Promise.resolve();
    case "cancel_message":
      engine.isAgentWorking = false;
      return Promise.resolve();
    case "send_message":
      return Promise.resolve();
    case "abandoned_draft":
      return Promise.resolve(engine.draft);
    case "pick_project":
    case "save_project_as":
      return Promise.resolve(true);
    case "save_project":
    case "discard_draft":
    case "close_without_saving":
    case "cancel_opening":
      return Promise.resolve();
    default:
      return null;
  }
}

function summarize(part_id: string, name: string): PartSummary {
  return {
    part_id,
    name,
    mesh_id: 1,
    bounds: { min: [0, 0, 0] },
    pose: { position: [0, 0, 0], rotation: [0, 0, 0], scale: 1 },
    own_rotation: [0, 0, 0],
    own_scale: 1,
    follows: null,
    visible: true,
    material: {},
  } as unknown as PartSummary;
}

/** Sends a change to the page, and answers with its version. */
function finishRequest(
  { outcome }: Payload,
  parts: PartSummary[],
  steps: Pick<ModelUpdate, "can_undo" | "can_redo">,
  kind: ModelUpdate["kind"],
): Promise<void> {
  const order = parts.map((part) => part.part_id);
  engine.version += 1;
  const is_agent_working = engine.isAgentWorking;
  engine.show({ version: engine.version, kind, parts, order, ...steps, is_agent_working });
  outcome.answer({ Ok: engine.version });
  return Promise.resolve();
}

/** Answers like the engine, with the translated names and an empty mesh. */
function answer(command: string, payload: Payload): Promise<unknown> {
  const { model, outcome, updates } = payload;
  const noSteps = { can_undo: false, can_redo: false };
  if (command === "watch_scene") {
    const { version, openParts: parts } = engine;
    const order = parts.map((part) => part.part_id);
    engine.show = updates.answer;
    const is_agent_working = engine.isAgentWorking;
    engine.show({ version, kind: "whole", parts, order, ...noSteps, is_agent_working });
    return Promise.resolve();
  }
  if (engine.isBroken) {
    outcome.answer({ Err: { code: "invalid_shape", detail: "parts[0]: broken" } });
    return Promise.resolve();
  }
  if (command === "open_project") {
    const refusal = engine.refusals.shift();
    if (refusal) {
      outcome.answer({ Err: { code: refusal, detail: refusal } });
      return Promise.resolve();
    }
    engine.tell({ ...NO_FILE, name: "barco", has_file: true, kept: "saved" });
    return finishRequest(payload, [], noSteps, "opened");
  }
  if (command !== "open_parts") {
    return finishRequest(payload, [], { can_undo: false, can_redo: true }, "change");
  }
  const { request, names, name } = model;
  const { parts } = JSON.parse(request) as { parts: { name: string }[] };
  engine.models += 1;
  const summaries = parts.map(({ name }, index) =>
    summarize(`part_${engine.models}_${index}`, names[name] ?? name),
  );
  engine.tell({ ...NO_FILE, name });
  const steps = { can_undo: engine.isEdited, can_redo: false };
  return finishRequest(payload, summaries, steps, "opened");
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

/** Does something and waits for everything that it starts, also for React to draw it. */
function finish(action: () => void): Promise<void> {
  return act(async () => {
    action();
    await new Promise((resolve) => setTimeout(resolve));
  });
}

describe("editor", () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
    // jsdom has the element, but not a way to open it.
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
    };
    localStorage.clear();
    engine.isBroken = false;
    engine.version = 0;
    engine.openParts = [];
    engine.isEdited = false;
    engine.isAgentWorking = false;
    engine.wouldLose = false;
    engine.draft = null;
    engine.refusals = [];
    engine.connections = { chosen: null, connections: [] };
    engine.invoke.mockReset().mockImplementation((command: string, payload: Payload) => {
      if (command === "preview_transform") return Promise.resolve([]);
      if (command === "part_mesh") return Promise.resolve(new ArrayBuffer(1));
      return answerAboutProject(command, payload) ?? answer(command, payload);
    });
    // jsdom does not have it, and nothing changes its size there.
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      },
    );
    vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
    vi.spyOn(navigator, "language", "get").mockReturnValue("es-AR");
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  const pick = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

  it("starts with an example in the language of the user", async () => {
    openEditor();
    await screen.findByRole("button", { name: "Cofre del tesoro" });
    expect(screen.getByText("Tapa")).toBeDefined();
    expect(requests("open_parts")).toHaveLength(1);
  });

  it("keeps the model of the user when the page loads again", async () => {
    openEditor();
    await screen.findByText("Tapa");
    cleanup();
    engine.openParts = [summarize("part_mine", "Mi pieza")];
    openEditor();
    await screen.findByTitle("Mi pieza");
    expect(screen.queryByText("Tapa")).toBeNull();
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
    await finish(() => pick("English"));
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

  /** Opens the menu of the project, and picks an item. */
  async function pickInMenu(project: string, item: string): Promise<void> {
    fireEvent.click(await screen.findByRole("button", { name: project }));
    pick(item);
    await act(async () => Promise.resolve());
  }

  it("opens a project that the user picks, and a new one", async () => {
    openEditor();
    await pickInMenu("Cofre del tesoro", "Abrir…Ctrl+O");
    await screen.findByRole("button", { name: "barco" });
    expect(screen.queryByText("Tapa")).toBeNull();
    expect(screen.getByRole("status").textContent).toBe("Guardado");
    await pickInMenu("barco", "Nuevo");
    await waitFor(() => expect(requests("open_project")).toHaveLength(2));
    expect(engine.invoke).toHaveBeenCalledWith(
      "open_project",
      expect.objectContaining({ origin: { from: "new" } }),
    );
  });

  it("asks about the changes after the file is picked, because the model can change until then", async () => {
    openEditor();
    await screen.findByText("Tapa");
    let choose: (isPicked: boolean) => void = () => {};
    const picking = () =>
      engine.invoke.mockImplementationOnce(
        () => new Promise<boolean>((resolve) => (choose = resolve)),
      );
    picking();
    await pickInMenu("Cofre del tesoro", "Abrir…Ctrl+O");
    engine.wouldLose = true;
    await act(() => Promise.resolve(choose(true)));
    await screen.findByRole("dialog", { name: "¿Guardar los cambios?" });
    expect(requests("open_project")).toHaveLength(0);
    pick("Cancelar");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(requests("open_project")).toHaveLength(0);

    picking();
    await pickInMenu("Cofre del tesoro", "Abrir…Ctrl+O");
    await act(() => Promise.resolve(choose(false)));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("asks again if the model changed before the other one opened", async () => {
    engine.refusals = ["model_changed"];
    openEditor();
    await screen.findByText("Tapa");
    const asked = requests("would_lose_changes").length;
    await pickInMenu("Cofre del tesoro", "Abrir…Ctrl+O");
    await screen.findByRole("button", { name: "barco" });
    expect(requests("would_lose_changes")).toHaveLength(asked + 2);
    expect(requests("pick_project")).toHaveLength(1);
    expect(requests("open_project")).toHaveLength(2);
    expect(engine.invoke).toHaveBeenCalledWith(
      "open_project",
      expect.objectContaining({ since: 7 }),
    );
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("opens one of the last projects", async () => {
    openEditor();
    await screen.findByText("Tapa");
    const path = "/home/ana/barco.meshaix";
    act(() => engine.tell({ recent: [{ name: "barco", path }] }));
    fireEvent.click(screen.getByRole("button", { name: "Cofre del tesoro" }));
    expect(screen.queryByTitle(path)).toBeNull();
    pick("Abrir reciente");
    fireEvent.click(screen.getByTitle(path));
    await waitFor(() =>
      expect(engine.invoke).toHaveBeenCalledWith(
        "open_project",
        expect.objectContaining({ origin: { from: "recent", path } }),
      ),
    );
  });

  it("asks before losing changes, and goes on only if the user wants", async () => {
    engine.wouldLose = true;
    openEditor();
    await pickInMenu("Cofre del tesoro", "Espada");
    const dialog = await screen.findByRole("dialog", { name: "¿Guardar los cambios?" });
    expect(dialog.textContent).toContain("«Cofre del tesoro» todavía no tiene un archivo");
    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
    expect(requests("undo")).toHaveLength(0);
    pick("Cancelar");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByText("Tapa")).toBeDefined();

    await pickInMenu("Cofre del tesoro", "Espada");
    await screen.findByRole("dialog");
    pick("No guardar");
    await screen.findByText("Empuñadura");
    expect(requests("save_project_as")).toHaveLength(0);

    await pickInMenu("Espada", "Jarrón");
    await screen.findByRole("dialog");
    pick("Guardar como…");
    await waitFor(() => expect(requests("open_parts")).toHaveLength(3));
    expect(requests("save_project_as")).toHaveLength(1);
  });

  it("asks before closing the window", async () => {
    engine.wouldLose = true;
    openEditor();
    await screen.findByText("Tapa");
    act(() => engine.close());
    await screen.findByRole("dialog");
    expect(requests("close_without_saving")).toHaveLength(0);
    pick("No guardar");
    await waitFor(() => expect(requests("close_without_saving")).toHaveLength(1));
  });

  /** Starts opening a project that does not answer until it is told to. */
  async function openSlowly(): Promise<(code: string) => Promise<void>> {
    openEditor();
    await screen.findByText("Tapa");
    fireEvent.click(screen.getByTestId("viewer"));
    let fail: (code: string) => void = () => {};
    const answerNow = engine.invoke.getMockImplementation();
    engine.invoke.mockImplementation((command, payload) => {
      if (command !== "open_project") return answerNow?.(command, payload) ?? Promise.resolve();
      fail = (code) => payload.outcome.answer({ Err: { code, detail: code } });
      return Promise.resolve();
    });
    pick("Cofre del tesoro");
    await finish(() => pick("Nuevo"));
    expect(requests("open_project")).toHaveLength(1);
    return (code) => finish(() => fail(code));
  }

  it("lets the user stop a project that is opening, and keeps the one on screen", async () => {
    const fail = await openSlowly();
    expect(screen.queryByText("Abriendo…")).toBeNull();
    await screen.findByText("Abriendo…");
    pick("Cancelar");
    expect(requests("cancel_opening")).toHaveLength(1);
    await fail("cancelled");
    expect(screen.queryByText("Abriendo…")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByDisplayValue("Tapa")).toBeDefined();
  });

  it("opens what the user picks last, and cancels what was opening", async () => {
    const fail = await openSlowly();
    pick("Cofre del tesoro");
    await finish(() => pick("Espada"));
    expect(requests("cancel_opening")).toHaveLength(1);
    expect(requests("open_parts")).toHaveLength(1);
    await fail("cancelled");
    expect(await screen.findByText("Empuñadura")).toBeDefined();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("asks before closing when the project that was opening is cancelled", async () => {
    const fail = await openSlowly();
    engine.wouldLose = true;
    await finish(() => engine.close());
    expect(screen.queryByRole("dialog")).toBeNull();
    await fail("cancelled");
    expect(screen.getByRole("dialog", { name: "¿Guardar los cambios?" })).toBeDefined();
    await finish(() => pick("No guardar"));
    expect(requests("close_without_saving")).toHaveLength(1);
  });

  it("does not let the user change a model that is about to go", async () => {
    const fail = await openSlowly();
    const isInert = (element: HTMLElement) => element.closest("[inert]") !== null;
    const controls = [
      screen.getByTitle("Tapa"),
      screen.getByTestId("viewer"),
      screen.getByRole("textbox", { name: "Nombre" }),
    ];
    expect(controls.map(isInert)).toEqual([true, true, true]);
    fireEvent.keyDown(document.body, { key: "Delete" });
    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
    expect(requests("edit_scene")).toHaveLength(0);
    expect(requests("undo")).toHaveLength(0);
    await fail("cancelled");
    expect(controls.map(isInert)).toEqual([false, false, false]);
    fireEvent.keyDown(document.body, { key: "Delete" });
    expect(requests("edit_scene")).toHaveLength(1);
  });

  it("asks one thing at a time if the window is closed during a question", async () => {
    engine.wouldLose = true;
    openEditor();
    await pickInMenu("Cofre del tesoro", "Espada");
    await screen.findByRole("dialog");
    await finish(() => engine.close());
    await finish(() => pick("Cancelar"));
    expect(requests("close_without_saving")).toHaveLength(0);
    expect(screen.getByRole("dialog")).toBeDefined();
    await finish(() => pick("No guardar"));
    expect(requests("close_without_saving")).toHaveLength(1);
    expect(requests("open_parts")).toHaveLength(1);
  });

  it("saves with the keyboard, in a new file only if there is none", async () => {
    openEditor();
    await screen.findByText("Tapa");
    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    await waitFor(() => expect(requests("save_project_as")).toHaveLength(1));
    act(() => engine.tell({ name: "barco", has_file: true, kept: "saved" }));
    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    await waitFor(() => expect(requests("save_project")).toHaveLength(1));
    expect(requests("save_project_as")).toHaveLength(1);
  });

  /** Writes in the name of a part without confirming it, in a project with a file. */
  async function typeName(name: string): Promise<HTMLInputElement> {
    openEditor();
    await screen.findByText("Tapa");
    act(() => engine.tell({ name: "barco", has_file: true, kept: "saved" }));
    fireEvent.click(screen.getByTestId("viewer"));
    const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Nombre" });
    act(() => field.focus());
    fireEvent.change(field, { target: { value: name } });
    return field;
  }

  const sent = () => engine.invoke.mock.calls.map(([command]) => command);

  it("confirms what the user is typing before saving, and waits for it", async () => {
    const field = await typeName("Techo");
    let finish = () => {};
    engine.invoke.mockImplementationOnce((_, payload) => {
      const steps = { can_undo: true, can_redo: false };
      finish = () => void finishRequest(payload, [], steps, "change");
      return Promise.resolve();
    });
    fireEvent.keyDown(field, { key: "s", ctrlKey: true });
    await act(async () => new Promise((resolve) => setTimeout(resolve, 20)));
    expect(sent().at(-1)).toBe("edit_scene");
    expect(document.activeElement).toBe(field);
    act(() => finish());
    await waitFor(() => expect(sent().at(-1)).toBe("save_project"));
  });

  it("saves the rest if what the user is typing is not valid", async () => {
    const field = await typeName("Techo");
    engine.isBroken = true;
    fireEvent.keyDown(field, { key: "s", ctrlKey: true });
    await waitFor(() => expect(requests("save_project")).toHaveLength(1));
    expect(field.value).toBe("Techo");
    await waitFor(() => expect(field.getAttribute("aria-invalid")).toBe("true"));
  });

  it("opens from a field, but leaves it Delete", async () => {
    const field = await typeName("Techo");
    fireEvent.keyDown(field, { key: "Delete" });
    expect(requests("edit_scene")).toHaveLength(0);
    fireEvent.keyDown(field, { key: "o", ctrlKey: true });
    await waitFor(() => expect(requests("pick_project")).toHaveLength(1));
    expect(requests("edit_scene")).toHaveLength(1);
  });

  it("does not rename an example that was saved", async () => {
    openEditor();
    await pickInMenu("Cofre del tesoro", "Guardar como…");
    act(() => engine.tell({ name: "barco", has_file: true, kept: "saved" }));
    pick("barco");
    await finish(() => pick("English"));
    expect(screen.getByRole("heading", { name: "Parts" })).toBeDefined();
    expect(screen.getByText("Tapa")).toBeDefined();
    expect(requests("open_parts")).toHaveLength(1);
  });

  it("explains why it could not save, and lets the user replace the file", async () => {
    openEditor();
    await screen.findByText("Tapa");
    const problem = { code: "changed_file" as const, detail: "another program" };
    act(() => engine.tell({ name: "barco", has_file: true, kept: "failed", problem }));
    expect(screen.getByRole("alert").textContent).toContain("Otro programa cambió el archivo");
    pick("Cerrar este aviso");
    expect(screen.queryByRole("alert")).toBeNull();
    pick("No se guardó");
    pick("Reemplazar el archivo");
    await waitFor(() =>
      expect(engine.invoke).toHaveBeenCalledWith("save_project", { replaces: true }),
    );
    act(() => engine.tell({ kept: "saved", problem: null }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("selects with Ctrl+A only what is in a field", async () => {
    openEditor();
    await screen.findByText("Tapa");
    fireEvent.click(screen.getByText("Tapa"));
    // It gives false when the web view does not do anything else with the key.
    const selectAll = (target: Element) => fireEvent.keyDown(target, { key: "a", ctrlKey: true });
    expect(selectAll(document.body)).toBe(false);
    expect(selectAll(screen.getByRole("slider", { name: "Rugosidad" }))).toBe(false);
    expect(selectAll(screen.getByRole("textbox", { name: "Nombre" }))).toBe(true);
  });

  it("explains why it could not save as another file", async () => {
    openEditor();
    await screen.findByText("Tapa");
    engine.invoke.mockRejectedValueOnce({ code: "disk_full", detail: "no space" });
    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("No queda espacio en el disco"),
    );
  });

  it("offers what a crash left, and recovers it", async () => {
    engine.draft = { name: "Espada", saved_at: Date.UTC(2027, 0, 3, 12) };
    openEditor();
    const dialog = await screen.findByRole("dialog", { name: "¿Recuperar tu trabajo?" });
    expect(dialog.textContent).toMatch(/«Espada».*3 de enero de 2027/);
    pick("Recuperar");
    await waitFor(() =>
      expect(engine.invoke).toHaveBeenCalledWith(
        "open_project",
        expect.objectContaining({ origin: { from: "draft" } }),
      ),
    );
    expect(requests("discard_draft")).toHaveLength(0);
  });

  it("offers the next draft if one does not open, and explains why", async () => {
    engine.draft = { name: "Espada", saved_at: 0 };
    engine.refusals = ["damaged_file"];
    openEditor();
    await screen.findByRole("dialog");
    engine.draft = { name: "Jarrón", saved_at: 0 };
    pick("Recuperar");
    await waitFor(() => expect(screen.getByRole("dialog").textContent).toContain("«Jarrón»"));
    expect(screen.getByRole("alert").textContent).toContain("dañado");
  });

  it("offers the next draft after discarding one, and leaves it for later with Escape", async () => {
    engine.draft = { name: "Espada", saved_at: 0 };
    openEditor();
    await screen.findByRole("dialog");
    engine.draft = { name: null, saved_at: 0 };
    pick("Descartar");
    await waitFor(() => expect(screen.getByRole("dialog").textContent).toContain("«Sin título»"));
    expect(requests("discard_draft")).toHaveLength(1);
    fireEvent(screen.getByRole("dialog"), new Event("cancel", { cancelable: true }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(requests("discard_draft")).toHaveLength(1);
  });

  describe("while the agent works", () => {
    const NOTICE = "El agente está trabajando. Podrás editar cuando termine.";
    let order: string[] = [];

    /** Starts or ends the work of the agent, which changes no part. */
    const setWorking = (isWorking: boolean) =>
      finish(() => {
        engine.isAgentWorking = isWorking;
        engine.version += 1;
        engine.show({
          version: engine.version,
          kind: "change",
          parts: [],
          order,
          can_undo: true,
          can_redo: true,
          is_agent_working: isWorking,
        });
      });

    /** Opens the example with the lid selected, and something to undo. */
    const openLid = async () => {
      openEditor();
      await screen.findByText("Tapa");
      const [[, { model }]] = requests("open_parts") as [string, Payload][];
      const { parts } = JSON.parse(model.request) as { parts: unknown[] };
      order = parts.map((_, index) => `part_${engine.models}_${index}`);
      await setWorking(false);
      fireEvent.click(screen.getByTestId("viewer"));
      engine.invoke.mockClear();
    };
    const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
    const nameField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Nombre" });
    const roughness = () => screen.getByRole<HTMLInputElement>("slider", { name: "Rugosidad" });
    const changes = () =>
      ["edit_scene", "undo", "redo", "open_parts"].flatMap((command) => requests(command));

    it("blocks what changes the model and says why, until it ends", async () => {
      await openLid();
      for (const isWorking of [true, false]) {
        await setWorking(isWorking);
        expect(screen.queryByText(NOTICE) !== null).toBe(isWorking);
        expect(nameField().readOnly).toBe(isWorking);
        expect(roughness().disabled).toBe(isWorking);
        for (const name of ["Deshacer", "Rehacer", "Eliminar pieza", "Mate", "Ocultar"]) {
          expect(button(name).disabled, name).toBe(isWorking);
        }
        expect(button("Ocultar: Tapa").ariaDisabled).toBe(String(isWorking));
        fireEvent.click(button("Cofre del tesoro"));
        expect(button("English").disabled).toBe(isWorking);
        fireEvent.keyDown(button("English"), { key: "Escape" });
      }
      expect(changes()).toEqual([]);
    });

    it("ignores the shortcuts, but still selects", async () => {
      await openLid();
      await setWorking(true);
      fireEvent.keyDown(document.body, { key: "Delete" });
      fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
      fireEvent.keyDown(document.body, { key: "z", ctrlKey: true, shiftKey: true });
      fireEvent.click(button("Ocultar: Tapa"));
      expect(changes()).toEqual([]);
      fireEvent.click(screen.getByTitle("Cuerpo"));
      expect(nameField().value).toBe("Cuerpo");
      await setWorking(false);
      await finish(() => fireEvent.keyDown(document.body, { key: "z", ctrlKey: true }));
      expect(requests("undo")).toHaveLength(1);
    });

    it("drops what was not confirmed when it starts", async () => {
      await openLid();
      act(() => nameField().focus());
      fireEvent.change(nameField(), { target: { value: "Techo" } });
      const before = roughness().value;
      fireEvent.change(roughness(), { target: { value: "90" } });
      const scale = () => screen.getByRole<HTMLInputElement>("slider", { name: "Escala" });
      fireEvent.drag(screen.getByTestId("viewer"));
      expect([roughness().value, scale().value]).toEqual(["90", "150"]);

      await setWorking(true);
      expect(nameField().value).toBe("Tapa");
      expect([roughness().value, scale().value]).toEqual([before, "100"]);

      await setWorking(false);
      // The user lets go of everything after the agent ends.
      fireEvent.dragEnd(screen.getByTestId("viewer"));
      fireEvent.pointerUp(window);
      act(() => nameField().blur());
      expect(nameField().value).toBe("Tapa");
      expect([roughness().value, scale().value]).toEqual([before, "100"]);
      const edits = requests("edit_scene");
      expect(edits).toEqual([]);
    });

    it("gives back the value of a field that is confirmed too late", async () => {
      await openLid();
      engine.invoke.mockImplementationOnce((_, { outcome }) => {
        outcome.answer({ Err: { code: "agent_working", detail: "working" } });
        return Promise.resolve();
      });
      act(() => nameField().focus());
      fireEvent.change(nameField(), { target: { value: "Techo" } });
      await finish(() => nameField().blur());
      expect(requests("edit_scene")).toHaveLength(1);
      expect(nameField().value).toBe("Tapa");
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("is still blocked if the page loads again, and goes back to normal when it ends", async () => {
      await openLid();
      cleanup();
      engine.isAgentWorking = true;
      order = ["part_mine"];
      engine.openParts = [summarize("part_mine", "Mi pieza")];
      openEditor();
      fireEvent.click(await screen.findByTitle("Mi pieza"));
      expect(screen.getByText(NOTICE)).toBeDefined();
      expect(nameField().readOnly).toBe(true);
      await setWorking(false);
      expect(screen.queryByText(NOTICE)).toBeNull();
      expect(nameField().readOnly).toBe(false);
      expect(requests("open_parts")).toEqual([]);
    });

    it("asks whether to cancel the request before opening another project", async () => {
      await openLid();
      await setWorking(true);
      fireEvent.click(button("Cofre del tesoro"));
      await finish(() => fireEvent.click(button("Nuevo")));
      expect(screen.getByRole("dialog").textContent).toContain("¿Cancelar el pedido?");
      await finish(() => fireEvent.click(button("Dejar que termine")));
      expect(requests("cancel_message")).toHaveLength(0);
      expect(requests("open_project")).toHaveLength(0);

      fireEvent.click(button("Cofre del tesoro"));
      await finish(() => fireEvent.click(button("Nuevo")));
      engine.wouldLose = true;
      await finish(() => fireEvent.click(button("Cancelar el pedido")));
      expect(requests("cancel_message")).toHaveLength(1);
      // What was there before the request still has to be saved.
      expect(screen.getByRole("dialog").textContent).toContain("¿Guardar los cambios?");
      await finish(() => fireEvent.click(button("No guardar")));
      expect(requests("open_project")).toHaveLength(1);
    });

    it("asks whether to cancel the request before closing the window", async () => {
      await openLid();
      await setWorking(true);
      await finish(() => engine.close());
      await finish(() => fireEvent.click(button("Cancelar el pedido")));
      expect(requests("cancel_message")).toHaveLength(1);
      expect(requests("close_without_saving")).toHaveLength(1);
    });

    it("does not translate an example while the agent works on it", async () => {
      openEditor();
      await screen.findByText("Tapa");
      engine.isAgentWorking = true;
      fireEvent.click(button("Cofre del tesoro"));
      await finish(() => fireEvent.click(button("English")));
      expect(requests("open_parts")).toHaveLength(1);
      expect(screen.queryByRole("alert")).toBeNull();
    });
  });

  it("undoes a request from the chat, but leaves Ctrl+Z to what is being written", async () => {
    engine.isEdited = true;
    engine.connections = { chosen: "a", connections: [{ id: "a", name: "Prueba" }] };
    openEditor();
    await screen.findByText("Tapa");
    fireEvent.click(screen.getByTestId("viewer"));
    const field = screen.getByRole("textbox", { name: "Pedido para el agente" });
    const undo = () => finish(() => fireEvent.keyDown(field, { key: "z", ctrlKey: true }));
    fireEvent.change(field, { target: { value: "más alto" } });
    await undo();
    expect(requests("undo")).toHaveLength(0);
    await finish(() => fireEvent.keyDown(field, { key: "Enter" }));
    expect(requests("send_message")).toEqual([
      ["send_message", { text: "más alto", selectedPart: expect.stringMatching(/_3$/) as string }],
    ]);
    fireEvent.keyDown(field, { key: "Delete" });
    await undo();
    expect(requests("undo")).toHaveLength(1);
    expect(requests("edit_scene")).toHaveLength(0);
  });

  it("keeps what was written when there is no model to send it to", async () => {
    openEditor();
    await screen.findByText("Tapa");
    const field = screen.getByRole("textbox", { name: "Pedido para el agente" });
    fireEvent.change(field, { target: { value: "más alto" } });
    await finish(() => fireEvent.keyDown(field, { key: "Enter" }));
    expect(screen.getByRole("dialog").textContent).toContain("Conecta tu modelo");
    const closes = screen.getAllByRole("button", { name: "Cerrar" });
    // The first one is the one of the window.
    fireEvent.click(closes[closes.length - 1]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByDisplayValue("más alto")).toBe(field);
    expect(requests("send_message")).toHaveLength(0);
  });
});
