// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import type { ScenePart } from "../viewer/scene";
import { InspectorPanel } from "./InspectorPanel";
import { useMaterialPreview } from "./useMaterialPreview";

const LID = {
  id: "lid",
  name: "Lid",
  isVisible: true,
  material: { color: "#8a5a33", metallic: 0, roughness: 0.5 },
} as ScenePart;
const BODY = { ...LID, id: "body", name: "Body" };

const edit = vi.fn<(kind: string, request: object) => Promise<boolean>>();

/** Applies the changes like the engine. */
function Inspector() {
  const [lid, setLid] = useState(LID);
  const change = async (kind: string, request: object) => {
    const isDone = await edit(kind, request);
    if (isDone && kind === "rename_part") setLid((part) => ({ ...part, ...request }));
    if (isDone && kind === "set_material") {
      setLid((part) => ({ ...part, material: { ...part.material, ...request } }));
    }
    return isDone;
  };
  const { parts, preview, commit } = useMaterialPreview([lid, BODY], change);
  return (
    <InspectorPanel
      part={parts[0]}
      parts={parts}
      onRename={(part_id, name) => change("rename_part", { part_id, name })}
      onSetVisibility={(part_id, visible) => void change("set_visibility", { part_id, visible })}
      onDelete={(part_id) => void change("delete_part", { part_id })}
      onPreviewMaterial={preview}
      onCommitMaterial={commit}
      onChangeMaterial={(part_id, values) => change("set_material", { part_id, ...values })}
    />
  );
}

function openInspector(): void {
  render(
    <I18nProvider>
      <Inspector />
    </I18nProvider>,
  );
}

const nameField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Name" });
const roughness = () => screen.getByRole<HTMLInputElement>("slider", { name: "Roughness" });
const isPressed = (name: string) => screen.getByRole("button", { name }).ariaPressed;

function type(field: HTMLInputElement, value: string, key: string): void {
  field.focus();
  fireEvent.change(field, { target: { value } });
  fireEvent.keyDown(field, { key });
}

beforeEach(() => {
  localStorage.clear();
  edit.mockReset().mockResolvedValue(true);
  vi.spyOn(navigator, "language", "get").mockReturnValue("en");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it("renames once with Enter, and gives the name back with Escape", async () => {
  openInspector();
  type(nameField(), "Old", "Escape");
  expect(nameField().value).toBe("Lid");
  fireEvent.blur(nameField());
  expect(edit).not.toHaveBeenCalled();
  type(nameField(), "Old lid", "Enter");
  await waitFor(() => expect(document.activeElement).not.toBe(nameField()));
  expect(edit.mock.calls).toEqual([["rename_part", { part_id: "lid", name: "Old lid" }]]);
  expect(nameField().value).toBe("Old lid");
});

it("explains an empty name and keeps what was typed", async () => {
  openInspector();
  type(nameField(), "  ", "Enter");
  expect((await screen.findByRole("alert")).textContent).toContain("at least one letter");
  expect(nameField().value).toBe("  ");
  expect(document.activeElement).toBe(nameField());
  expect(edit).not.toHaveBeenCalled();
});

it("explains a repeated name while it is typed, and lets the user keep it", async () => {
  openInspector();
  type(nameField(), "bódy", "Enter");
  expect(screen.getByRole("status").textContent).toContain("Another part has this name");
  await waitFor(() => expect(edit).toHaveBeenCalledOnce());
  expect(nameField().value).toBe("bódy");
});

it("shows every move of a drag and sends a single change", async () => {
  openInspector();
  for (const value of ["60", "75", "90"]) {
    fireEvent.input(roughness(), { target: { value } });
    expect(screen.getByText(`${value}%`)).toBeDefined();
  }
  expect(isPressed("Matte")).toBe("true");
  expect(edit).not.toHaveBeenCalled();
  roughness().dispatchEvent(new Event("change", { bubbles: true }));
  await waitFor(() => expect(edit).toHaveBeenCalledOnce());
  expect(edit).toHaveBeenCalledWith("set_material", { part_id: "lid", roughness: 0.9 });
  expect(roughness().value).toBe("90");
});

it("goes back to the real material when a change fails", async () => {
  edit.mockResolvedValue(false);
  openInspector();
  fireEvent.input(roughness(), { target: { value: "90" } });
  roughness().dispatchEvent(new Event("change", { bubbles: true }));
  await waitFor(() => expect(roughness().value).toBe("50"));
});

it("sets both values of a finish, and marks it only while they match", async () => {
  openInspector();
  expect(isPressed("Satin")).toBe("true");
  fireEvent.click(screen.getByRole("button", { name: "Metal" }));
  await waitFor(() => expect(isPressed("Metal")).toBe("true"));
  expect(edit.mock.calls).toEqual([
    ["set_material", { part_id: "lid", metallic: 0.9, roughness: 0.3 }],
  ]);
  fireEvent.input(roughness(), { target: { value: "31" } });
  expect(isPressed("Metal")).toBe("false");
});

it("takes a typed color, and explains one that is wrong", async () => {
  openInspector();
  const code = screen.getByRole<HTMLInputElement>("textbox", { name: "Color code" });
  type(code, "brown", "Enter");
  expect((await screen.findByRole("alert")).textContent).toContain("not a color code");
  expect(code.value).toBe("brown");
  type(code, "F00", "Enter");
  await waitFor(() => expect(code.value).toBe("#ff0000"));
  expect(edit.mock.calls).toEqual([["set_material", { part_id: "lid", color: "#ff0000" }]]);
});

it("changes the shade with the keyboard, once for each time a key is held", () => {
  openInspector();
  fireEvent.click(screen.getByRole("button", { name: "Pick a color" }));
  const shade = screen.getByRole("slider", { name: "Strength and brightness" });
  fireEvent.keyDown(shade, { key: "ArrowUp" });
  fireEvent.keyDown(shade, { key: "ArrowUp", repeat: true });
  expect(edit).not.toHaveBeenCalled();
  fireEvent.keyUp(shade, { key: "ArrowUp" });
  fireEvent.blur(shade);
  expect(edit).toHaveBeenCalledOnce();
});

it("hides and deletes the part", () => {
  openInspector();
  fireEvent.click(screen.getByRole("button", { name: "Hide" }));
  fireEvent.click(screen.getByRole("button", { name: "Delete part" }));
  expect(edit.mock.calls).toEqual([
    ["set_visibility", { part_id: "lid", visible: false }],
    ["delete_part", { part_id: "lid" }],
  ]);
});

it("remembers the help and the folded sections", () => {
  openInspector();
  fireEvent.click(screen.getByRole("button", { name: "Help" }));
  expect(screen.getByText(/looks like it is made of/)).toBeDefined();
  fireEvent.click(screen.getByRole("button", { name: "Material" }));
  cleanup();
  openInspector();
  expect(isPressed("Help")).toBe("true");
  expect(screen.getByRole("button", { name: "Material" }).ariaExpanded).toBe("false");
  expect(screen.queryByRole("slider", { name: "Roughness" })).toBeNull();
});
