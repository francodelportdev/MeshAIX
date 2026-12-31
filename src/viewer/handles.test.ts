import { BoxGeometry, PerspectiveCamera, Vector2, Vector3 } from "three";
import { describe, expect, it } from "vitest";
import { TO_VIEW } from "./framing";
import {
  findHandle,
  handleFrame,
  handleLines,
  startDrag,
  type HandleMode,
  type HandleView,
} from "./handles";
import type { ScenePart } from "./scene";

const [WIDTH, HEIGHT] = [800, 600];

function partOf(changes: Partial<ScenePart> = {}, size = 1): ScenePart {
  return {
    id: "part",
    pose: { position: [0, 0, 0], rotation: [0, 0, 0], scale: 1 },
    ownRotation: [0, 0, 0],
    ownScale: 1,
    follows: null,
    mirror: [],
    geometry: new BoxGeometry(size, size, size),
    ...changes,
  } as unknown as ScenePart;
}

/** Looks at the center from a place in the axes of the model. */
function lookFrom(x: number, y: number, z: number): HandleView {
  const camera = new PerspectiveCamera(40, WIDTH / HEIGHT, 0.001, 1000);
  camera.position.copy(new Vector3(x, y, z).applyMatrix4(TO_VIEW));
  camera.lookAt(0, 0, 0);
  camera.updateMatrixWorld();
  return { camera, width: WIDTH, height: HEIGHT };
}

function open(mode: HandleMode, view: HandleView, part = partOf(), parts = [part]) {
  const frame = handleFrame(mode, part, parts);
  const lines = handleLines(view, frame);
  const drag = (axis: number | null, from: Vector2) => startDrag(view, frame, axis, from, part);
  return { frame, lines, drag };
}

function screenPoint({ camera }: HandleView, point: Vector3): Vector2 {
  const { x, y } = point.clone().applyMatrix4(TO_VIEW).project(camera);
  return new Vector2(((x + 1) / 2) * WIDTH, ((1 - y) / 2) * HEIGHT);
}

const VIEW = lookFrom(1, -3, 2);

describe("handles on screen", () => {
  it("have the same size in a gem and in a house", () => {
    const lengths = [0.05, 50].map((distance) => {
      const view = lookFrom(0, -distance, 0);
      const [x] = open("move", view, partOf({}, distance / 10)).lines;
      return x.points[0].distanceTo(x.points[1]);
    });
    expect(lengths[0]).toBeCloseTo(72, 1);
    expect(lengths[1]).toBeCloseTo(lengths[0], 6);
  });

  it("can be grabbed a few pixels away, and leave the center free", () => {
    const { lines } = open("move", VIEW);
    const [start, end] = lines[2].points;
    const middle = start.clone().lerp(end, 0.5);
    expect(findHandle(lines, middle.clone().add(new Vector2(8, 0)))?.axis).toBe(2);
    expect(findHandle(lines, middle.clone().add(new Vector2(14, 0)))).toBeNull();
    expect(findHandle(lines, new Vector2(WIDTH / 2, HEIGHT / 2))).toBeNull();
  });

  it("leaves out an arrow that points at the camera", () => {
    const { lines } = open("move", lookFrom(0, -3, 0));
    expect(lines.map((line) => line.axis)).toEqual([0, 2]);
  });

  it("go to the center of the shape, also in a mirrored and turned part", () => {
    const geometry = new BoxGeometry(1, 1, 1).translate(2, 0, 0);
    const pose = { position: [0, 0, 1], rotation: [0, 0, 90], scale: 2 };
    const part = partOf({ geometry, mirror: ["x"], pose } as unknown as Partial<ScenePart>);
    const { x, y, z } = handleFrame("move", part, [part]).center;
    expect([x, y, z].map((value) => Math.round(value * 1e6) / 1e6 + 0)).toEqual([0, -4, 1]);
  });
});

describe("dragging a handle", () => {
  it("keeps the part under the pointer while it moves", () => {
    const { drag } = open("move", VIEW);
    const axis = new Vector3(1, 0, 0);
    const follow = drag(0, screenPoint(VIEW, axis.clone().multiplyScalar(0.2)));
    const result = follow(screenPoint(VIEW, axis.clone().multiplyScalar(0.7)), false);
    expect(result?.amount).toBeCloseTo(0.5, 2);
    expect(result?.change.position?.slice(1)).toEqual([null, null]);
  });

  it("adds to where the part was, in steps of 5 cm with Ctrl", () => {
    const part = partOf({ pose: { position: [0.013, 0, 0], rotation: [0, 0, 0], scale: 1 } });
    const { drag } = open("move", VIEW, part);
    const follow = drag(0, screenPoint(VIEW, new Vector3(0.2, 0, 0)));
    const result = follow(screenPoint(VIEW, new Vector3(0.46, 0, 0)), true);
    expect(result?.amount).toBeCloseTo(0.25, 9);
    expect(result?.change.position?.[0]).toBeCloseTo(0.263, 9);
  });

  it("turns as much as the pointer goes around, also past half a turn", () => {
    const view = lookFrom(0, -0.01, 4);
    const { drag } = open("turn", view, partOf({ ownRotation: [0, 0, 10] }));
    const at = (degrees: number) => {
      const angle = (degrees * Math.PI) / 180;
      return screenPoint(view, new Vector3(Math.cos(angle) * 0.5, Math.sin(angle) * 0.5, 0));
    };
    const follow = drag(2, at(0));
    for (const degrees of [60, 120, 179]) follow(at(degrees), false);
    const result = follow(at(200), false);
    expect(result?.amount).toBeCloseTo(200, 1);
    expect(result?.change.rotation?.[2]).toBeCloseTo(210, 1);
    expect(follow(at(200), true)?.amount).toBe(195);
  });

  it("turns with a ring seen from the side, the way its front moves", () => {
    const view = lookFrom(0, -4, 0);
    const { drag } = open("turn", view);
    const start = new Vector2(WIDTH / 2, HEIGHT / 2);
    const follow = drag(2, start);
    expect(follow(start.clone().add(new Vector2(40, 0)), false)?.amount).toBeGreaterThan(20);
    expect(follow(start.clone().add(new Vector2(-40, 0)), false)?.amount).toBeLessThan(-20);
  });

  it("scales with the distance to the center, in steps of 10% with Ctrl", () => {
    const { lines, drag } = open("scale", VIEW, partOf({ ownScale: 0.8 }));
    const [, knob] = lines[0].points;
    const center = new Vector2(WIDTH / 2, HEIGHT / 2);
    const follow = drag(null, knob);
    expect(follow(center.clone().lerp(knob, 1.5), false)?.change).toEqual({ scale: 120 });
    expect(follow(center.clone().lerp(knob, 1.57), true)?.change).toEqual({ scale: 130 });
    expect(follow(center.clone().lerp(knob, -2), false)?.change).toEqual({ scale: 1 });
  });

  it("points each ring where the engine turns that number, on top of the base", () => {
    const base = partOf({
      id: "base",
      pose: { position: [0, 0, 0], rotation: [0, 0, 90], scale: 1 },
    });
    const part = partOf({ follows: "base", ownRotation: [90, 0, 0] });
    const { axes } = handleFrame("turn", part, [base, part]);
    const rounded = axes.map((axis) => axis.toArray().map((value) => Math.round(value) + 0));
    expect(rounded).toEqual([
      [0, 1, 0],
      [0, 0, 1],
      [1, 0, 0],
    ]);
  });
});
