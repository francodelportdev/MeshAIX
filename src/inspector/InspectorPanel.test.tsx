// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { BoxGeometry } from "three";
import { I18nProvider } from "../i18n/I18nProvider";
import type { PartPose, ScenePart, Vector } from "../viewer/scene";
import { InspectorPanel } from "./InspectorPanel";
import { useMaterialPreview } from "./useMaterialPreview";
import { useTransformPreview, type TransformChange } from "./useTransformPreview";

const LID = {
  id: "lid",
  name: "Lid",
  isVisible: true,
  bottom: 0.4,
  pose: { position: [0.536629832, -0.25, 0.4], rotation: [0, 0, 45], scale: 1.5 },
  ownRotation: [0, 0, 0],
  ownScale: 1,
  follows: "body",
  isAdjusted: false,
  material: { color: "#8a5a33", metallic: 0, roughness: 0.5 },
  geometry: new BoxGeometry(0.8, 0.5, 0.1),
} as unknown as ScenePart;
const BODY: ScenePart = { ...LID, id: "body", name: "Body", bottom: 0, follows: null };

const edit = vi.fn<(kind: string, request: object) => Promise<boolean>>();
const previewTransform = vi.fn<(request: object) => Promise<PartPose[] | null>>();
const onSelect = vi.fn();

function fill(axes: TransformChange["position"], [x, y, z]: Vector): Vector {
  return [axes?.[0] ?? x, axes?.[1] ?? y, axes?.[2] ?? z];
}

const allParts = (lid: ScenePart) => [lid, bodyPart];
let bodyPart = BODY;

/** Applies the changes like the engine. */
function Inspector() {
  const [lid, setLid] = useState(LID);
  const change = async (kind: string, request: object) => {
    const isDone = await edit(kind, request);
    if (isDone && kind === "rename_part") setLid((part) => ({ ...part, ...request }));
    if (isDone && kind === "set_material") {
      setLid((part) => ({ ...part, material: { ...part.material, ...request } }));
    }
    if (isDone && kind === "transform_part") {
      const { position, rotation, scale } = request as TransformChange;
      setLid((part) => ({
        ...part,
        isAdjusted: true,
        pose: { ...part.pose, position: fill(position, part.pose.position) },
        ownRotation: fill(rotation, part.ownRotation),
        ownScale: scale ? scale / 100 : part.ownScale,
      }));
    }
    return isDone;
  };
  const transform = useTransformPreview(allParts(lid), { edit: change, previewTransform });
  const { parts, preview, commit } = useMaterialPreview(transform.parts, change);
  return (
    <InspectorPanel
      part={parts[0]}
      parts={parts}
      onRename={(part_id, name) => change("rename_part", { part_id, name })}
      onSetVisibility={(part_id, visible) => void change("set_visibility", { part_id, visible })}
      onDelete={(part_id) => void change("delete_part", { part_id })}
      onPreviewMaterial={preview}
      onCommitMaterial={commit}
      transform={transform}
      onPlaceOnFloor={(part_id) => void change("place_on_floor", { part_id })}
      onReset={(part_id) => void change("reset_part", { part_id })}
      onSelect={onSelect}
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
  bodyPart = BODY;
  onSelect.mockReset();
  edit.mockReset().mockResolvedValue(true);
  previewTransform.mockReset().mockResolvedValue([]);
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

const field = (name: string) => screen.getByRole<HTMLInputElement>("textbox", { name });

it("shows short numbers, and changes only the axis that was typed", async () => {
  openInspector();
  expect(field("Position X").value).toBe("0.537");
  type(field("Position X"), "0.537", "Enter");
  expect(edit).not.toHaveBeenCalled();
  type(field("Position Y"), "1,25", "Enter");
  await waitFor(() => expect(field("Position Y").value).toBe("1.25"));
  type(field("Rotation Z"), "-30.5", "Enter");
  await waitFor(() => expect(field("Rotation Z").value).toBe("-30.5"));
  expect(edit.mock.calls).toEqual([
    ["transform_part", { part_id: "lid", position: [null, 1.25, null] }],
    ["transform_part", { part_id: "lid", rotation: [null, null, -30.5] }],
  ]);
});

it("explains a text that is not a number and one out of the limits, and keeps them", async () => {
  openInspector();
  type(field("Position X"), "one", "Enter");
  expect((await screen.findByRole("alert")).textContent).toContain("not a number");
  expect(field("Position X").value).toBe("one");
  fireEvent.keyDown(field("Position X"), { key: "Escape" });
  expect(field("Position X").value).toBe("0.537");
  type(field("Scale %"), "0", "Enter");
  expect((await screen.findByRole("alert")).textContent).toContain("from 1 to 10000");
  expect(edit).not.toHaveBeenCalled();
});

it("changes a number with the arrows, once for each time one is held", async () => {
  openInspector();
  const turn = field("Rotation X");
  for (let press = 0; press < 3; press++) fireEvent.keyDown(turn, { key: "ArrowUp" });
  fireEvent.keyDown(turn, { key: "ArrowDown" });
  expect(turn.value).toBe("2");
  expect(previewTransform).toHaveBeenCalled();
  expect(edit).not.toHaveBeenCalled();
  fireEvent.keyUp(turn, { key: "ArrowDown" });
  await waitFor(() => expect(edit).toHaveBeenCalledOnce());
  expect(edit).toHaveBeenCalledWith("transform_part", {
    part_id: "lid",
    rotation: [2, null, null],
  });
});

it("sends one change when a drag of the scale ends, and shows the real value out of its range", async () => {
  openInspector();
  const slider = screen.getByRole<HTMLInputElement>("slider", { name: "Scale" });
  fireEvent.pointerDown(slider);
  for (const value of ["120", "150"]) fireEvent.input(slider, { target: { value } });
  expect(field("Scale %").value).toBe("150");
  expect(edit).not.toHaveBeenCalled();
  fireEvent.pointerUp(window);
  slider.dispatchEvent(new Event("change", { bubbles: true }));
  await waitFor(() => expect(edit).toHaveBeenCalledOnce());
  expect(edit).toHaveBeenCalledWith("transform_part", { part_id: "lid", scale: 150 });
  type(field("Scale %"), "300", "Enter");
  await waitFor(() => expect(field("Scale %").value).toBe("300"));
  expect(slider.value).toBe("200");
});

it("names the part it follows, and selects it", () => {
  openInspector();
  fireEvent.click(screen.getByRole("button", { name: "Body" }));
  expect(onSelect).toHaveBeenCalledWith("body");
});

it("offers the floor and the reset only when they would change something", async () => {
  openInspector();
  const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
  expect([button("Place on floor").disabled, button("Reset").disabled]).toEqual([true, true]);
  type(field("Position Z"), "2", "Enter");
  await waitFor(() => expect(button("Reset").disabled).toBe(false));
  fireEvent.click(button("Reset"));
  expect(edit).toHaveBeenLastCalledWith("reset_part", { part_id: "lid" });
  cleanup();
  bodyPart = { ...BODY, bottom: -0.35 };
  openInspector();
  fireEvent.click(button("Place on floor"));
  expect(edit).toHaveBeenLastCalledWith("place_on_floor", { part_id: "lid" });
});

it("gives the size of the part and not of its box when it is turned", () => {
  openInspector();
  const section = screen.getByRole("button", { name: "Geometry" });
  expect(section.ariaExpanded).toBe("false");
  fireEvent.click(section);
  expect(screen.getByText("1.2 × 0.75 × 0.15 m")).toBeDefined();
  expect(screen.getByText("12")).toBeDefined();
});
