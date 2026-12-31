// @vitest-environment jsdom
import { BoxGeometry, PerspectiveCamera, type Vector2 } from "three";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createHandleControl } from "./handleControl";
import { handleFrame, handleLines, type HandleView } from "./handles";
import type { ScenePart } from "./scene";

const [WIDTH, HEIGHT] = [800, 600];
const PART = {
  id: "part",
  pose: { position: [0, 0, 0], rotation: [0, 0, 0], scale: 1 },
  ownRotation: [0, 0, 0],
  ownScale: 1,
  mirror: [],
  geometry: new BoxGeometry(1, 1, 1),
} as unknown as ScenePart;

const camera = new PerspectiveCamera(40, WIDTH / HEIGHT);
camera.position.set(2, 2, 4);
camera.lookAt(0, 0, 0);
camera.updateMatrixWorld();
const view: HandleView = { camera, width: WIDTH, height: HEIGHT };
const frame = handleFrame("move", PART, [PART]);
const [start, end] = handleLines(view, frame)[0].points;
const grabbed = start.clone().lerp(end, 0.5);

const [onStart, onDrag, onEnd, onCamera, onShortcut] = Array.from({ length: 5 }, () => vi.fn());
let canvas: HTMLElement;
let control: { dispose: () => void };

beforeEach(() => {
  vi.clearAllMocks();
  canvas = document.createElement("div");
  canvas.getBoundingClientRect = () => new DOMRect(0, 0, WIDTH, HEIGHT);
  canvas.setPointerCapture = vi.fn();
  document.body.replaceChildren(canvas);
  // As the camera and the selection do, before the handles exist.
  for (const type of ["pointerdown", "pointermove", "pointerup", "wheel"]) {
    canvas.addEventListener(type, onCamera);
  }
  window.addEventListener("keydown", onShortcut);
  control = createHandleControl({
    canvas,
    getView: () => view,
    getHandles: () => ({ part: PART, frame }),
    isSnapKey: (event) => event.ctrlKey,
    onHover: vi.fn(),
    onStart,
    onDrag,
    onEnd,
  });
});
afterEach(() => {
  control.dispose();
  window.removeEventListener("keydown", onShortcut);
});

function send(type: string, { x, y }: Vector2, changes: PointerEventInit = {}): void {
  const buttons = type === "pointerup" ? 0 : 1;
  const place = { clientX: x, clientY: y, button: 0, buttons, bubbles: true };
  canvas.dispatchEvent(new PointerEvent(type, { ...place, ...changes }));
}
const press = (key: string, init: KeyboardEventInit = {}) =>
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...init }));

it("drags a handle without telling the camera or the selection", () => {
  send("pointerdown", grabbed);
  send("pointermove", end);
  canvas.dispatchEvent(new WheelEvent("wheel", { cancelable: true }));
  send("pointerup", end);
  expect(onStart).toHaveBeenCalledWith(0);
  expect(onDrag).toHaveBeenCalledTimes(1);
  expect(onEnd.mock.calls).toEqual([[false]]);
  expect(onCamera).not.toHaveBeenCalled();
});

it("leaves the rest of the view to the camera", () => {
  const corner = start.clone().set(5, 5);
  send("pointerdown", corner);
  send("pointermove", grabbed);
  send("pointerup", grabbed);
  expect(onCamera).toHaveBeenCalledTimes(3);
  send("pointerdown", grabbed, { button: 2, buttons: 2 });
  expect(onStart).not.toHaveBeenCalled();
});

it("cancels with Escape, and ignores the mouse until the next press", () => {
  send("pointerdown", grabbed);
  send("pointermove", end);
  press("Escape");
  expect(onEnd.mock.calls).toEqual([[true]]);
  onDrag.mockClear();
  send("pointermove", grabbed);
  send("pointerup", grabbed);
  expect(onDrag).not.toHaveBeenCalled();
  expect(onEnd).toHaveBeenCalledTimes(1);
});

it("keeps the shortcuts away during a drag, and snaps when Ctrl goes down", () => {
  send("pointerdown", grabbed);
  send("pointermove", end);
  press("Delete");
  expect(onShortcut).not.toHaveBeenCalled();
  press("Control", { ctrlKey: true });
  const { amount } = onDrag.mock.lastCall?.[0] as { amount: number };
  expect(amount / 0.05).toBeCloseTo(Math.round(amount / 0.05), 9);
  send("pointerup", end);
  press("Delete");
  expect(onShortcut).toHaveBeenCalledTimes(1);
});

it("ends the drag if the button was released out of its sight", () => {
  send("pointerdown", grabbed);
  send("pointermove", end, { buttons: 0 });
  expect(onEnd.mock.calls).toEqual([[false]]);
});
