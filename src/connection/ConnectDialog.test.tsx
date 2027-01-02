// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import en from "../i18n/en.json";
import { ConnectDialog } from "./ConnectDialog";
import { useConnections, type ConnectionDraft, type SavedConnection } from "./useConnections";

const KEY = "sk-very-secret-0123456789";

const rust = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, options?: unknown) => Promise<unknown>>(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: rust.invoke }));

const DEEPSEEK: SavedConnection = {
  id: "one",
  name: "DeepSeek",
  address: "https://api.deepseek.com",
  model: "deepseek-flash",
  reasoning: null,
  key: "keychain",
};
const LOCAL: SavedConnection = {
  id: "two",
  name: "Ollama",
  address: "http://localhost:11434/v1",
  model: "qwen3",
  reasoning: null,
  key: "none",
};

let saved: SavedConnection[];
let chosen: string | null;
/** What the server answers, or what Rust fails with. */
let replies: Record<string, () => Promise<unknown>>;
const onClose = vi.fn();

function answer(command: string, options?: unknown): Promise<unknown> {
  const reply = replies[command];
  if (reply) return reply();
  const { id = "", draft } = (options ?? {}) as { id?: string; draft?: ConnectionDraft };
  if (command === "choose_connection") chosen = id;
  if (command === "delete_connection") saved = saved.filter((one) => one.id !== id);
  if (command === "delete_key") saved = saved.map((one) => ({ ...one, key: "none" }));
  if (command === "save_connection" && draft) {
    const key = draft.key ? "keychain" : "none";
    saved = [...saved, { ...draft, id: draft.id ?? "new", key }];
    chosen = draft.id ?? "new";
  }
  return Promise.resolve(command === "stop_asking" ? null : { chosen, connections: saved });
}

function Page() {
  return <ConnectDialog connections={useConnections()} onClose={onClose} />;
}

async function open(...connections: SavedConnection[]): Promise<void> {
  saved = connections;
  chosen = connections[0]?.id ?? null;
  render(
    <I18nProvider>
      <Page />
    </I18nProvider>,
  );
  await settle(() => {});
}

/** Does something, and waits for the answers that it causes. */
const settle = (change: () => unknown) =>
  act(async () => {
    change();
    await new Promise((resolve) => setTimeout(resolve));
  });
const field = (name: string) => screen.getByLabelText<HTMLInputElement>(name);
const type = (name: string, value: string) => fireEvent.change(field(name), { target: { value } });
const press = (name: string | RegExp) =>
  settle(() => fireEvent.click(screen.getByRole("button", { name })));
const options = () => within(screen.getByRole("listbox")).getAllByRole("option");
const calls = (command: string) =>
  rust.invoke.mock.calls.filter(([name]) => name === command).map(([, options]) => options);
const fail = (code: string) => () =>
  // Rust sends its errors as plain objects.
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
  Promise.reject({ code, detail: `detail of ${code}` });

describe("connect dialog", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
    };
    replies = {};
    rust.invoke.mockReset().mockImplementation(answer);
    onClose.mockReset();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("fills in the address of each service, and leaves one empty", async () => {
    await open();
    expect(field("Address").value).toBe("https://api.deepseek.com");
    const pick = (value: string) =>
      fireEvent.change(screen.getByLabelText("Service"), { target: { value } });
    pick("OpenRouter");
    expect(field("Address").value).toBe("https://openrouter.ai/api/v1");
    expect(field("Name").value).toBe("OpenRouter");
    pick("");
    expect([field("Address").value, field("Name").value]).toEqual(["", ""]);

    await press(/^Local model/);
    expect(field("Address").value).toBe("http://localhost:11434/v1");
    expect(screen.getByText(en["connection.sentNowhere"])).toBeTruthy();
    expect(field("Key (optional)")).toBeTruthy();
  });

  it("does not take a key that was typed to another service", async () => {
    await open();
    type("Key", KEY);
    fireEvent.change(screen.getByLabelText("Service"), { target: { value: "OpenAI" } });
    expect(field("Key").value).toBe("");
  });

  it("chooses how much to think only where the service takes it", async () => {
    await open();
    const pick = (label: string, value: string) =>
      fireEvent.change(screen.getByLabelText(label), { target: { value } });
    pick("Reasoning", "low");
    type("Model", "deepseek-flash");
    await press("Test connection");
    expect(calls("test_connection")).toMatchObject([{ draft: { reasoning: "low" } }]);
    pick("Reasoning", "");
    await press("Test connection");
    expect(calls("test_connection")[1]).toMatchObject({ draft: { reasoning: null } });

    pick("Reasoning", "none");
    type("Address", "https://api.example.com/v1");
    expect(screen.queryByLabelText("Reasoning")).toBeNull();
    await press("Save");
    expect(calls("save_connection")).toMatchObject([{ draft: { reasoning: null } }]);
  });

  it("says who gets what is sent", async () => {
    await open();
    expect(screen.getByText(/What is sent to api.deepseek.com:/)).toBeTruthy();
    type("Address", "http://localhost:11434/v1");
    expect(screen.getByText(en["connection.sentNowhere"])).toBeTruthy();
    type("Model", "kimi-k2.6:cloud");
    expect(screen.getByText(en["connection.sentToCloud"])).toBeTruthy();
  });

  it("saves, and forgets the key", async () => {
    await open();
    expect(field("Key").type).toBe("password");
    await press("Save");
    expect(screen.getByText(en["connection.needsModel"])).toBeTruthy();
    expect(calls("save_connection")).toEqual([]);

    type("Model", "deepseek-flash");
    type("Key", ` ${KEY} `);
    await press("Save");
    expect(calls("save_connection")).toEqual([
      {
        draft: {
          id: null,
          name: "DeepSeek",
          address: "https://api.deepseek.com",
          model: "deepseek-flash",
          reasoning: null,
          key: KEY,
        },
      },
    ]);
    expect(screen.getByRole<HTMLInputElement>("radio").checked).toBe(true);
    await press("Edit DeepSeek");
    expect(document.body.innerHTML).not.toContain(KEY);
    expect(screen.getByText(en["connection.keyInKeychain"])).toBeTruthy();
  });

  it("replaces and deletes a saved key", async () => {
    await open(DEEPSEEK);
    await press("Edit DeepSeek");
    await press("Replace");
    expect(document.activeElement).toBe(field("Key"));
    type("Key", KEY);
    await press("Keep the saved one");
    await press("Test connection");
    expect(calls("test_connection")).toMatchObject([{ draft: { id: "one", key: null } }]);

    await press("Delete key");
    expect(calls("delete_key")).toEqual([{ id: "one" }]);
    expect(document.activeElement).toBe(field("Key"));
  });

  it("asks for another key if the address changes", async () => {
    await open(DEEPSEEK);
    await press("Edit DeepSeek");
    type("Address", "https://api.deepseek.com/v1");
    expect(screen.getByText(en["connection.keyInKeychain"])).toBeTruthy();
    type("Address", "https://example.com/v1");
    expect(screen.getByText(en["connection.keyMoved"])).toBeTruthy();
    expect(field("Key").value).toBe("");
  });

  it.each([
    "wrong_key",
    "no_balance",
    "unknown_model",
    "server_off",
    "no_internet",
    "no_tools",
  ] as const)("explains what to do about %s", async (code) => {
    replies.test_connection = fail(code);
    await open(DEEPSEEK);
    await press("Edit DeepSeek");
    await press("Test connection");
    const alert = within(screen.getByRole("alert"));
    expect(alert.getByText(en["connection.worksNot"])).toBeTruthy();
    expect(alert.getByText(en[`problem.${code}`])).toBeTruthy();
    expect(alert.getByText(`detail of ${code}`)).toBeTruthy();
    // It was about another model.
    type("Model", "other");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says that it works, and warns that the test spends tokens", async () => {
    replies.test_connection = () => Promise.resolve({ tokens: 1234 });
    await open(DEEPSEEK);
    await press("Edit DeepSeek");
    expect(screen.getByText(en["connection.testCost"])).toBeTruthy();
    await press("Test connection");
    expect(screen.getByText("Works fully. The test used 1,234 tokens.")).toBeTruthy();
  });

  it("stops a test, and when the window closes", async () => {
    let finish: (spent: { tokens: number }) => void = () => {};
    replies.test_connection = () => new Promise((resolve) => (finish = resolve));
    await open(DEEPSEEK);
    await press("Edit DeepSeek");
    await press("Test connection");
    expect(screen.getByText(en["connection.testing"])).toBeTruthy();
    await press("Stop the test");
    expect(calls("stop_asking")).toHaveLength(1);
    await settle(() => finish({ tokens: 5 }));
    expect(screen.queryByText(/Works fully/)).toBeNull();

    await press("Test connection");
    cleanup();
    expect(calls("stop_asking")).toHaveLength(2);
  });

  it("picks a model of the list with the keyboard", async () => {
    replies.list_models = () => Promise.resolve(["alpha", "beta", "beta-mini"]);
    await open();
    const look = screen.getByRole("button", { name: "Show models" });
    look.focus();
    await press("Show models");
    const model = field("Model");
    expect(document.activeElement).toBe(model);
    expect(options()).toHaveLength(3);
    type("Model", "bet");
    expect(options()).toHaveLength(2);
    fireEvent.keyDown(model, { key: "ArrowDown" });
    fireEvent.keyDown(model, { key: "ArrowDown" });
    fireEvent.keyDown(model, { key: "Enter" });
    expect(model.value).toBe("beta-mini");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(calls("save_connection")).toEqual([]);

    fireEvent.keyDown(model, { key: "ArrowDown" });
    // Without this, the window would close too.
    expect(fireEvent.keyDown(model, { key: "Escape" })).toBe(false);
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("lets the user write the model if there is no list", async () => {
    replies.list_models = fail("wrong_address");
    await open();
    await press("Show models");
    expect(screen.getByText(en["connection.noList"])).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    replies.list_models = fail("wrong_key");
    await press("Show models");
    expect(screen.getByText(en["problem.wrong_key"])).toBeTruthy();
  });

  it("changes the connection to use, and asks before deleting one", async () => {
    await open(DEEPSEEK, LOCAL);
    await settle(() => fireEvent.click(screen.getAllByRole("radio")[1]));
    expect(calls("choose_connection")).toEqual([{ id: "two" }]);
    expect(screen.getByText(en["connection.sentNowhere"])).toBeTruthy();

    await press("Delete DeepSeek");
    expect(document.activeElement?.textContent).toBe("Cancel");
    await press("Cancel");
    expect(calls("delete_connection")).toEqual([]);
    await press("Delete DeepSeek");
    await press("Delete");
    expect(calls("delete_connection")).toEqual([{ id: "one" }]);
    expect(screen.getAllByRole("radio")).toEqual([document.activeElement]);
  });

  it("warns that a key lasts until the app closes without a keychain", async () => {
    await open({ ...DEEPSEEK, key: "session" });
    expect(screen.getByRole("alert").textContent).toBe(en["connection.noKeychain"]);
    cleanup();
    await open({ ...DEEPSEEK, key: "none" });
    expect(screen.getByText(en["connection.noKey"])).toBeTruthy();
  });

  it("keeps what was written if it cannot be saved", async () => {
    replies.save_connection = fail("settings_not_written");
    await open();
    type("Model", "deepseek-flash");
    type("Key", KEY);
    await press("Save");
    expect(screen.getByText(en["problem.settings_not_written"])).toBeTruthy();
    expect(field("Key").value).toBe(KEY);
  });
});
