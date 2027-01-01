// @vitest-environment jsdom
import { BoxGeometry, Mesh, PerspectiveCamera, Scene, Vector3 } from "three";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createNavigation, wheelScale, zoomToward, type Navigation } from "./navigation";
import type { ScenePart, Vector } from "./scene";

const WIDTH = 800;
const HEIGHT = 600;
const PART: ScenePart = {
  id: "part_1",
  name: "Box",
  alias: "box",
  size: [1, 1, 1],
  pose: { position: [0, 0, 0], rotation: [0, 0, 0], scale: 1 },
  bottom: 0,
  ownRotation: [0, 0, 0],
  ownScale: 1,
  follows: null,
  isAdjusted: false,
  material: { color: "#cccccc", metallic: 0, roughness: 0.5 },
  isVisible: true,
  mirror: [],
  meshId: 1,
  geometry: new BoxGeometry(1, 1, 1),
};

function createCanvas(): HTMLElement {
  const canvas = document.createElement("div");
  Object.defineProperties(canvas, {
    clientWidth: { value: WIDTH },
    clientHeight: { value: HEIGHT },
  });
  canvas.getBoundingClientRect = () => new DOMRect(0, 0, WIDTH, HEIGHT);
  canvas.setPointerCapture = vi.fn();
  canvas.releasePointerCapture = vi.fn();
  document.body.replaceChildren(canvas);
  return canvas;
}

describe("navigation", () => {
  const onPick = vi.fn();
  let canvas: HTMLElement;
  let camera: PerspectiveCamera;
  let navigation: Navigation;

  beforeEach(() => {
    onPick.mockReset();
    canvas = createCanvas();
    camera = new PerspectiveCamera(50, WIDTH / HEIGHT);
    const scene = new Scene();
    const mesh = new Mesh(PART.geometry);
    mesh.name = PART.id;
    scene.add(mesh);
    navigation = createNavigation({ camera, canvas, scene, redraw: vi.fn(), onPick });
    navigation.openView([PART]);
  });

  function drag(from: [number, number], to: [number, number], button = 0): void {
    const at = ([clientX, clientY]: [number, number]) => ({
      clientX,
      clientY,
      button,
      bubbles: true,
    });
    canvas.dispatchEvent(new PointerEvent("pointerdown", at(from)));
    canvas.dispatchEvent(new PointerEvent("pointermove", at(to)));
    canvas.dispatchEvent(new PointerEvent("pointerup", at(to)));
  }

  it("picks the part under a click, and none in the background", () => {
    drag([400, 300], [402, 302]);
    expect(onPick).toHaveBeenLastCalledWith("part_1");
    drag([5, 5], [5, 5]);
    expect(onPick).toHaveBeenLastCalledWith(null);
  });

  it("does not pick after a drag or with the right button", () => {
    drag([400, 300], [410, 300]);
    drag([400, 300], [400, 300], 2);
    expect(onPick).not.toHaveBeenCalled();
  });

  it("never goes through the surface under the pointer", () => {
    for (let step = 0; step < 200; step++) navigation.zoomIn();
    drag([400, 300], [400, 300]);
    expect(onPick).toHaveBeenCalledWith("part_1");
  });

  it("frames the model again after moving away from it", () => {
    const framed = camera.position.clone();
    navigation.zoomOut();
    expect(camera.position.distanceTo(framed)).toBeGreaterThan(0.1);
    navigation.fitView();
    expect(camera.position.distanceTo(framed)).toBeCloseTo(0);
  });

  it("frames one part without turning the view", () => {
    const direction = camera.getWorldDirection(new Vector3());
    const small = { ...PART, pose: { ...PART.pose, position: [3, 0, 0] as const, scale: 0.1 } };
    navigation.framePart(small as unknown as ScenePart);
    expect(camera.getWorldDirection(new Vector3()).distanceTo(direction)).toBeCloseTo(0);
    const center = new Vector3(3, 0, 0);
    expect(camera.position.distanceTo(center)).toBeLessThan(1);
    expect(center.sub(camera.position).normalize().distanceTo(direction)).toBeCloseTo(0);
    const framed = camera.position.clone();
    navigation.handleResize();
    expect(camera.position).toEqual(framed);
  });

  it("shows the floor of an empty project, wherever the camera was", () => {
    const house = { ...PART, pose: { ...PART.pose, position: [90, 0, 0] as Vector } };
    navigation.openView([house]);
    navigation.openView([]);
    expect(camera.position.length()).toBeLessThan(5);
    const middle = new Vector3(0, 0.5, 0).project(camera);
    expect(middle.x).toBeCloseTo(0);
    expect(middle.y).toBeCloseTo(0);
  });

  it("does not move the camera when a part changes", () => {
    const framed = camera.position.clone();
    navigation.setParts([{ ...PART, pose: { ...PART.pose, scale: 3 } }]);
    expect(camera.position).toEqual(framed);
  });

  it("keeps a view the user moved when the window changes its size", () => {
    navigation.zoomIn();
    const moved = camera.position.clone();
    navigation.handleResize();
    expect(camera.position).toEqual(moved);
  });
});

describe("zoom", () => {
  it("keeps the point under the pointer in its place", () => {
    const position = new Vector3(0, 0, 10);
    const target = new Vector3(0, 0, 0);
    const point = new Vector3(2, 1, 4);
    const before = point.clone().sub(position).normalize();
    zoomToward(position, target, point, 0.5);
    expect(point.clone().sub(position).normalize().distanceTo(before)).toBeCloseTo(0);
    expect(position.distanceTo(target)).toBeCloseTo(5);
  });

  it("undoes a turn of the wheel with the opposite one", () => {
    const turn = (deltaY: number) => wheelScale({ deltaY, deltaMode: WheelEvent.DOM_DELTA_PIXEL });
    expect(turn(-120)).toBeLessThan(1);
    expect(turn(-120) * turn(120)).toBeCloseTo(1);
  });
});
