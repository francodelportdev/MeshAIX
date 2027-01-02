// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import type { ScenePart } from "../viewer/scene";
import { EditingContext } from "./EditingContext";
import { PartsPanel } from "./PartsPanel";

const PARTS = Array.from(
  { length: 100 },
  (_, index) =>
    ({
      id: `part_${index}`,
      name: `Part ${index}`,
      isVisible: index !== 1,
      material: { color: "#808080" },
    }) as ScenePart,
);

const onFrame = vi.fn();
const onSetVisibility = vi.fn();
const scrollIntoView = vi.fn();

function Panel() {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [parts, setParts] = useState(PARTS);
  return (
    <I18nProvider>
      <button onClick={() => setSelectedId("part_80")}>viewer</button>
      <button
        onClick={() => {
          setParts(parts.filter((part) => part.id !== selectedId));
          setSelectedId("part_4");
        }}
      >
        delete
      </button>
      <PartsPanel
        parts={parts}
        selectedId={selectedId}
        onSelect={setSelectedId}
        onFrame={onFrame}
        onSetVisibility={onSetVisibility}
      />
    </I18nProvider>
  );
}

function row(index: number): HTMLElement {
  return screen.getByTitle(`Part ${index}`);
}

function selectedRow(): string | null | undefined {
  return document.querySelector<HTMLElement>("[aria-current=true]")?.title;
}

function press(key: string): void {
  fireEvent.keyDown(document.activeElement as Element, { key });
}

beforeEach(() => {
  localStorage.clear();
  vi.clearAllMocks();
  vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
  Element.prototype.scrollIntoView = scrollIntoView;
  render(<Panel />);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it("selects a row and brings to view the one picked in the viewer", () => {
  fireEvent.click(row(3));
  expect(selectedRow()).toBe("Part 3");
  scrollIntoView.mockClear();
  fireEvent.click(screen.getByRole("button", { name: "viewer" }));
  expect(selectedRow()).toBe("Part 80");
  expect(scrollIntoView.mock.contexts).toEqual([row(80).closest("li")]);
});

it("moves with the arrows and stops at the ends", () => {
  row(0).focus();
  press("ArrowUp");
  expect(selectedRow()).toBe("Part 0");
  press("ArrowDown");
  press("ArrowDown");
  expect(document.activeElement).toBe(row(2));
  press("End");
  press("ArrowDown");
  expect(selectedRow()).toBe("Part 99");
  press("Home");
  expect(document.activeElement).toBe(row(0));
});

it("has a single stop for Tab: the selected row and its eye", () => {
  fireEvent.click(row(50));
  const stops = [...document.querySelectorAll<HTMLElement>("li button")].filter(
    (button) => button.tabIndex === 0,
  );
  expect(stops.map((button) => button.title)).toEqual(["Part 50", "Hide: Part 50"]);
});

it("hides and shows parts, and says which ones are hidden", () => {
  fireEvent.click(screen.getByRole("button", { name: "Hide: Part 0" }));
  fireEvent.click(screen.getByRole("button", { name: "Show: Part 1" }));
  expect(onSetVisibility.mock.calls).toEqual([
    ["part_0", false],
    ["part_1", true],
  ]);
  expect(row(1).textContent).toContain("Hidden");
  expect(row(0).textContent).not.toContain("Hidden");
  expect(selectedRow()).toBeUndefined();
});

it("goes down the column of eyes with the arrows", () => {
  screen.getByRole("button", { name: "Hide: Part 0" }).focus();
  press("ArrowDown");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Show: Part 1" }));
});

it("keeps the focus in the list when the focused part is deleted", () => {
  row(3).focus();
  fireEvent.click(row(3));
  fireEvent.click(screen.getByRole("button", { name: "delete" }));
  expect(document.activeElement).toBe(row(4));
  press("ArrowDown");
  expect(selectedRow()).toBe("Part 5");
});

it("frames a part with a double click or Enter", () => {
  fireEvent.doubleClick(row(4));
  row(5).focus();
  press("Enter");
  expect(onFrame.mock.calls).toEqual([[PARTS[4]], [PARTS[5]]]);
  expect(selectedRow()).toBe("Part 5");
});

it("does not hide parts while the agent works, but still goes down their column", () => {
  cleanup();
  render(
    <EditingContext value={false}>
      <Panel />
    </EditingContext>,
  );
  const eye = (index: number) => screen.getByTitle(new RegExp(`: Part ${index}$`));
  eye(0).focus();
  press("ArrowDown");
  expect(document.activeElement).toBe(eye(1));
  expect(selectedRow()).toBe("Part 1");
  fireEvent.click(eye(1));
  expect(onSetVisibility).not.toHaveBeenCalled();
});
