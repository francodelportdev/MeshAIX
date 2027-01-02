// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import { ChatPanel } from "./ChatPanel";
import type { ChatAnswer, ChatMessage, LiveAnswer } from "./useChat";

interface App {
  invoke: Mock<(command: string, payload?: Record<string, unknown>) => Promise<unknown>>;
  /** Sends a change of the conversation, as Rust does. */
  tell: (update: object) => void;
}

const app = vi.hoisted((): App => ({ invoke: vi.fn(), tell: () => {} }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: app.invoke,
  Channel: class {
    constructor(readonly answer: unknown) {}
  },
}));

const ANSWER: ChatAnswer = {
  reply: "Listo, hice el cofre.",
  is_cancelled: false,
  problem: null,
  changes: { changed: [], deleted: [] },
  warnings: [],
  tokens: null,
  are_tokens_cut: false,
};
const LIVE: LiveAnswer = { activity: null, text: "" };
const connect = vi.fn();

function open(changes: Partial<Parameters<typeof ChatPanel>[0]> = {}): void {
  render(
    <I18nProvider>
      <main>
        <div>
          <ChatPanel
            projectName="Cofre"
            selectedId="part_1"
            isConnected
            isEmpty={false}
            canUndo
            onConnect={connect}
            {...changes}
          />
        </div>
      </main>
    </I18nProvider>,
  );
}

/** Shows a request that ended like that, or that did not end. */
function show(answer: Partial<ChatAnswer> | null, live = LIVE): void {
  const message: ChatMessage = {
    id: 1,
    text: "Hazme un cofre",
    selected_part: "part_9",
    answer: answer && { ...ANSWER, ...answer },
  };
  act(() => app.tell({ kind: "whole", messages: [message], is_working: !answer, live }));
}

const sent = (command: string) =>
  app.invoke.mock.calls.filter(([name]) => name === command).map(([, payload]) => payload);
const button = (name: string) => screen.getByRole("button", { name });
const field = () => screen.getByRole<HTMLTextAreaElement>("textbox");
const log = () => screen.getByRole("log").textContent;
const finish = (action: () => void) =>
  act(async () => {
    action();
    await new Promise((resolve) => setTimeout(resolve));
  });

describe("chat", () => {
  beforeEach(() => {
    localStorage.clear();
    connect.mockReset();
    // jsdom does not have it, and nothing changes its size there.
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      },
    );
    vi.spyOn(navigator, "language", "get").mockReturnValue("es-AR");
    app.invoke.mockReset().mockImplementation((command, payload) => {
      if (command === "watch_chat") {
        app.tell = (payload?.updates as { answer: typeof app.tell }).answer;
      }
      return Promise.resolve(command === "save_conversation");
    });
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("sends with Enter and makes a line with Shift+Enter", async () => {
    open();
    fireEvent.change(field(), { target: { value: "más alto" } });
    expect(fireEvent.keyDown(field(), { key: "Enter", shiftKey: true })).toBe(true);
    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
    expect(sent("send_message")).toEqual([]);
    await finish(() => {
      fireEvent.keyDown(field(), { key: "Enter" });
      fireEvent.keyDown(field(), { key: "Enter" });
    });
    expect(sent("send_message")).toEqual([{ text: "más alto", selectedPart: "part_1" }]);
    expect(field().value).toBe("");
  });

  it("does not send an empty text, and keeps one that was refused", async () => {
    open();
    await finish(() => fireEvent.click(button("Enviar")));
    expect(sent("send_message")).toEqual([]);
    app.invoke.mockRejectedValueOnce({ code: "agent_working", detail: "busy" });
    fireEvent.change(field(), { target: { value: "más alto" } });
    await finish(() => fireEvent.click(button("Enviar")));
    expect(screen.getByRole("alert").textContent).toContain("otro pedido");
    expect(field().value).toBe("más alto");
  });

  it("shows what the agent does and writes, and cancels", async () => {
    open();
    show(null);
    expect(log()).toContain("Pensando…");
    const activity = { kind: "building", part: "Tapa" } as const;
    act(() => app.tell({ kind: "live", live: { activity, text: "Voy a <b>armar" } }));
    expect(screen.getByRole("status").textContent).toBe("Armando: Tapa");
    expect(log()).toContain("Voy a <b>armar");
    expect(screen.queryByRole("button", { name: "Enviar" })).toBeNull();
    // The second click of a double one on Send.
    fireEvent.click(button("Cancelar"), { detail: 2 });
    expect(sent("cancel_message")).toHaveLength(0);
    await finish(() => fireEvent.click(button("Cancelar")));
    expect(sent("cancel_message")).toHaveLength(1);
    show({ is_cancelled: true });
    expect(log()).toContain("El modelo quedó como estaba antes");
    expect(button("Enviar")).toBeDefined();
  });

  it("ends with the answer, the warnings in plain words and the tokens", () => {
    open();
    const warnings = [
      { type: "floating" as const, parts: ["Tapa", "Aro"] },
      { type: "overlap" as const, parts: ["Clavo", "Base"] },
    ];
    show({ tokens: 12_345, warnings });
    expect(log()).toContain("Listo, hice el cofre.");
    expect(log()).toContain("sin tocar el resto: Tapa y Aro. Clavo casi no se ve");
    expect(log()).toContain("12.345 tokens");
    show({ tokens: null });
    expect(log()).not.toContain("tokens");
  });

  it("says what stayed when a request fails, and asks again for the same", async () => {
    open();
    const problem = { code: "connection_lost" as const, detail: "cut" };
    const changes = { changed: ["Base", "Tapa"], deleted: [] };
    show({ reply: "", problem, changes, tokens: 110, are_tokens_cut: true });
    expect(log()).toContain("La conexión se cortó");
    expect(log()).toContain("Esto quedó en el modelo: Base y Tapa. Lo demás no se aplicó. Ctrl+Z");
    expect(log()).toContain("Más de 110 tokens");
    expect(screen.getByText("Detalles").closest("details")?.open).toBe(false);
    await finish(() => fireEvent.click(button("Reintentar")));
    expect(sent("send_message")).toEqual([{ text: "Hazme un cofre", selectedPart: "part_9" }]);
    show({ reply: "", problem });
    expect(log()).toContain("No cambió nada en el modelo.");
  });

  it("offers ideas only in an empty project", async () => {
    open();
    expect(screen.queryByRole("button", { name: "Hazme una espada medieval" })).toBeNull();
    cleanup();
    open({ isEmpty: true });
    await finish(() => fireEvent.click(button("Hazme una espada medieval")));
    expect(sent("send_message")).toEqual([
      { text: "Hazme una espada medieval", selectedPart: null },
    ]);
  });

  it("offers to connect a model, and keeps the idea", async () => {
    open({ isEmpty: true, isConnected: false });
    await finish(() => fireEvent.click(button("Hazme una espada medieval")));
    expect(connect).toHaveBeenCalledTimes(1);
    expect(field().value).toBe("Hazme una espada medieval");
    fireEvent.click(button("Conectar un modelo"));
    expect(connect).toHaveBeenCalledTimes(2);
  });

  it("saves the conversation in a file", async () => {
    open();
    expect(screen.queryByRole("button", { name: "Guardar conversación" })).toBeNull();
    show({});
    await finish(() => fireEvent.click(button("Guardar conversación")));
    expect(sent("save_conversation")[0]?.texts).toMatchObject({
      file_name: "Cofre - conversación",
    });
    expect(screen.getByRole("status").textContent).toBe("Conversación guardada");
    app.invoke.mockRejectedValueOnce({ code: "disk_full", detail: "full" });
    await finish(() => fireEvent.click(button("Guardar conversación")));
    expect(screen.getByRole("alert").textContent).toContain("espacio");
  });

  it("changes its height with the keyboard, and remembers it", () => {
    // Only the whole column has a size here, as in the app, where a wrapper has none.
    const height = vi.spyOn(Element.prototype, "clientHeight", "get");
    height.mockImplementation(function (this: Element) {
      return this.tagName === "MAIN" ? 400 : 0;
    });
    open();
    const handle = () => screen.getByRole("separator");
    expect(handle().getAttribute("aria-valuenow")).toBe("72");
    fireEvent.keyDown(handle(), { key: "ArrowUp" });
    cleanup();
    open();
    expect(handle().getAttribute("aria-valuenow")).toBe("96");
    fireEvent.keyDown(handle(), { key: "End" });
    expect(handle().getAttribute("aria-valuenow")).toBe("200");
    fireEvent.keyDown(handle(), { key: "Home" });
    fireEvent.keyDown(handle(), { key: "ArrowDown" });
    expect(handle().getAttribute("aria-valuenow")).toBe("40");
    fireEvent.doubleClick(handle());
    expect(handle().getAttribute("aria-valuenow")).toBe("72");
  });
});
