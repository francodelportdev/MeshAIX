import { Euler, MathUtils, Matrix4, Quaternion, Ray, Vector2, Vector3 } from "three";
import type { PerspectiveCamera } from "three";
import { changeAxis, type TransformChange } from "../inspector/useTransformPreview";
import { TO_VIEW } from "./framing";
import type { ScenePart } from "./scene";

/** What the handles of the selected part do. */
export type HandleMode = "move" | "turn" | "scale";
export const HANDLE_MODES: HandleMode[] = ["move", "turn", "scale"];

/** In pixels, how long an arrow is. */
export const ARROW_LENGTH = 90;
/** Free space around the center, where a click picks the part. */
export const ARROW_START = 18;
export const RING_RADIUS = 80;
export const SCALE_LENGTH = 80;

/** How far from its line a handle can be grabbed. */
const GRAB_DISTANCE = 10;
const RING_POINTS = 48;
/** An arrow that points this close to the camera cannot be dragged with precision. */
const MAX_POINTING = 0.97;
/** A ring seen more from the side than this follows the mouse along a line. */
const MIN_FACING = 0.3;

const SNAP = { move: 0.05, turn: 15, scale: 10 };
const TURN_STEP = 0.1;
// The limits of the engine.
const MAX_POSITION = 10_000;
const MAX_ROTATION = 36_000;
const PERCENT = { min: 1, max: 10_000 };

const AXES = [new Vector3(1, 0, 0), new Vector3(0, 1, 0), new Vector3(0, 0, 1)];
const TO_MODEL = TO_VIEW.clone().invert();

/** What is needed to go between the screen and the model. */
export interface HandleView {
  camera: PerspectiveCamera;
  /** Of the canvas, in pixels. */
  width: number;
  height: number;
}

/** Where the handles are and where they point, in the axes of the model. */
export interface HandleFrame {
  mode: HandleMode;
  center: Vector3;
  /** The direction of each axis. */
  axes: Vector3[];
}

/** A handle on screen. The one of the scale has no axis. */
export interface HandleLine {
  axis: number | null;
  points: Vector2[];
}

/** What a drag does: the change for the engine, and its size to read. */
export interface DragResult {
  change: TransformChange;
  /** Meters or degrees since the start, or the final percent. */
  amount: number;
}

function turnOf(rotation: readonly number[]): Quaternion {
  const [x, y, z] = rotation.map(MathUtils.degToRad);
  return new Quaternion().setFromEuler(new Euler(x, y, z));
}

/** Finds where the handles of a part go. */
export function handleFrame(mode: HandleMode, part: ScenePart, parts: ScenePart[]): HandleFrame {
  const origin = new Vector3(...part.pose.position);
  if (mode === "turn") {
    const base = parts.find((other) => other.id === part.follows);
    const turn = turnOf(base?.pose.rotation ?? [0, 0, 0]);
    const [x, y] = part.ownRotation;
    // Each ring turns one number of the inspector, so it goes where the previous ones leave it.
    const axes = [
      AXES[0].clone().applyQuaternion(turn),
      AXES[1].clone().applyQuaternion(turn.clone().multiply(turnOf([x, 0, 0]))),
      AXES[2].clone().applyQuaternion(turn.clone().multiply(turnOf([x, y, 0]))),
    ];
    return { mode, center: origin, axes };
  }
  // The origin of a recipe may be far from its shape, and the user looks at the shape.
  const { geometry, pose, mirror } = part;
  if (!geometry.boundingBox) geometry.computeBoundingBox();
  const middle = geometry.boundingBox?.getCenter(new Vector3()) ?? new Vector3();
  const reflect = new Vector3(
    mirror.includes("x") ? -1 : 1,
    mirror.includes("y") ? -1 : 1,
    mirror.includes("z") ? -1 : 1,
  );
  const center = middle
    .multiply(reflect)
    .multiplyScalar(pose.scale)
    .applyQuaternion(turnOf(pose.rotation))
    .add(origin);
  return { mode, center, axes: AXES };
}

/** The directions of the screen, in the axes of the model. */
function screenDirections({ camera }: HandleView) {
  const toModel = new Matrix4().multiplyMatrices(TO_MODEL, camera.matrixWorld);
  const [right, up, back] = [new Vector3(), new Vector3(), new Vector3()];
  toModel.extractBasis(right, up, back);
  return { right, up, back, eye: new Vector3().setFromMatrixPosition(toModel) };
}

/** How many meters a pixel takes at a point. Zero or less if it is behind the camera. */
export function metersPerPixel(view: HandleView, point: Vector3): number {
  const { back, eye } = screenDirections(view);
  const depth = eye.sub(point).dot(back);
  return (2 * depth * Math.tan(MathUtils.degToRad(view.camera.fov) / 2)) / view.height;
}

function toScreen({ camera, width, height }: HandleView, point: Vector3): Vector2 {
  const { x, y } = point.clone().applyMatrix4(TO_VIEW).project(camera);
  return new Vector2(((x + 1) / 2) * width, ((1 - y) / 2) * height);
}

function rayThrough({ camera, width, height }: HandleView, { x, y }: Vector2): Ray {
  const origin = new Vector3().setFromMatrixPosition(camera.matrixWorld);
  const target = new Vector3((x / width) * 2 - 1, 1 - (y / height) * 2, 0.5).unproject(camera);
  return new Ray(origin, target.sub(origin).normalize()).applyMatrix4(TO_MODEL);
}

/** Points at the knob of the scale, up and to the right on screen. */
export function scaleDirection(view: HandleView): Vector3 {
  const { right, up } = screenDirections(view);
  return right.add(up).normalize();
}

/** Tells whether an arrow is seen from the side enough to drag it. */
export function canMoveAlong(view: HandleView, center: Vector3, axis: Vector3): boolean {
  const { eye } = screenDirections(view);
  return Math.abs(eye.sub(center).normalize().dot(axis)) < MAX_POINTING;
}

function acrossRing(axis: Vector3): [Vector3, Vector3] {
  const helper = Math.abs(axis.x) < 0.9 ? AXES[0] : AXES[1];
  const first = new Vector3().crossVectors(axis, helper).normalize();
  return [first, new Vector3().crossVectors(axis, first)];
}

/** Finds the lines of the handles on screen, with the ones that can be grabbed now. */
export function handleLines(view: HandleView, { mode, center, axes }: HandleFrame): HandleLine[] {
  const unit = metersPerPixel(view, center);
  if (unit <= 0) return [];
  const along = (direction: Vector3, pixels: number) =>
    toScreen(view, center.clone().addScaledVector(direction, pixels * unit));
  if (mode === "scale") {
    const direction = scaleDirection(view);
    return [
      { axis: null, points: [along(direction, ARROW_START), along(direction, SCALE_LENGTH)] },
    ];
  }
  if (mode === "move") {
    return axes.flatMap((direction, axis) =>
      canMoveAlong(view, center, direction)
        ? { axis, points: [along(direction, ARROW_START), along(direction, ARROW_LENGTH)] }
        : [],
    );
  }
  return axes.map((direction, axis) => {
    const [first, second] = acrossRing(direction);
    const points = Array.from({ length: RING_POINTS + 1 }, (_, index) => {
      const angle = (index / RING_POINTS) * 2 * Math.PI;
      const spoke = first.clone().multiplyScalar(Math.cos(angle));
      return along(spoke.addScaledVector(second, Math.sin(angle)), RING_RADIUS);
    });
    return { axis, points };
  });
}

function distanceToSegment(point: Vector2, start: Vector2, end: Vector2): number {
  const side = end.clone().sub(start);
  const share = point.clone().sub(start).dot(side) / Math.max(side.lengthSq(), Number.EPSILON);
  return start.addScaledVector(side, MathUtils.clamp(share, 0, 1)).distanceTo(point);
}

/** Finds the handle under the pointer, or the closest one. */
export function findHandle(lines: HandleLine[], pointer: Vector2): HandleLine | null {
  let closest: HandleLine | null = null;
  let shortest = GRAB_DISTANCE;
  for (const line of lines) {
    for (let index = 1; index < line.points.length; index++) {
      const [start, end] = [line.points[index - 1], line.points[index]];
      const distance = distanceToSegment(pointer, start.clone(), end);
      if (distance > shortest) continue;
      shortest = distance;
      closest = line;
    }
  }
  return closest;
}

/** Rounds to a multiple of a step, without leaving 0.30000000000000004. */
function roundToStep(value: number, step: number): number {
  return Number((Math.round(value / step) * step).toPrecision(12)) + 0;
}

/** Follows the pointer from the start of a drag. Null while its place makes no sense. */
export type Drag = (pointer: Vector2, isSnapping: boolean) => DragResult | null;

function placeAlong(ray: Ray, center: Vector3, axis: Vector3): number | null {
  const between = center.clone().sub(ray.origin);
  const slant = axis.dot(ray.direction);
  const spread = 1 - slant * slant;
  if (spread < 0.002) return null;
  const [onAxis, onRay] = [between.dot(axis), between.dot(ray.direction)];
  const isBehind = onRay - slant * onAxis < 0;
  return isBehind ? null : (slant * onRay - onAxis) / spread;
}

function startMove(
  view: HandleView,
  frame: HandleFrame,
  axis: number,
  start: Vector2,
  from: number,
) {
  const direction = frame.axes[axis];
  const place = (pointer: Vector2) =>
    placeAlong(rayThrough(view, pointer), frame.center, direction);
  const first = place(start);
  // A step smaller than a pixel, so a tiny part moves as smoothly as a house.
  const step = 10 ** Math.floor(Math.log10(metersPerPixel(view, frame.center)));
  const drag: Drag = (pointer, isSnapping) => {
    const now = place(pointer);
    if (first === null || now === null) return null;
    const amount = roundToStep(now - first, isSnapping ? SNAP.move : step);
    const position = MathUtils.clamp(from + amount, -MAX_POSITION, MAX_POSITION);
    return { change: { position: changeAxis(axis, position) }, amount: position - from };
  };
  return drag;
}

function startTurn(
  view: HandleView,
  frame: HandleFrame,
  axis: number,
  start: Vector2,
  from: number,
) {
  const { center } = frame;
  const normal = frame.axes[axis];
  const toEye = screenDirections(view).eye.sub(center).normalize();
  const [first, second] = acrossRing(normal);
  const angleAt = (pointer: Vector2): number | null => {
    const ray = rayThrough(view, pointer);
    const spoke = center.clone().sub(ray.origin);
    const distance = spoke.dot(normal) / ray.direction.dot(normal);
    if (!(distance > 0)) return null;
    const hit = ray.at(distance, new Vector3()).sub(center);
    return MathUtils.radToDeg(Math.atan2(hit.dot(second), hit.dot(first)));
  };
  // The front of the ring moves this way on screen.
  const front = center
    .clone()
    .addScaledVector(
      new Vector3().crossVectors(normal, toEye).normalize(),
      metersPerPixel(view, center),
    );
  const slide = toScreen(view, front).sub(toScreen(view, center)).normalize();
  const isFacing = Math.abs(normal.dot(toEye)) > MIN_FACING;

  let last = angleAt(start);
  let turned = 0;
  const drag: Drag = (pointer, isSnapping) => {
    if (isFacing) {
      const now = angleAt(pointer);
      if (now === null || last === null) return null;
      // Going past 180 degrees must not jump back a whole turn.
      turned += MathUtils.euclideanModulo(now - last + 180, 360) - 180;
      last = now;
    } else {
      turned = MathUtils.radToDeg(pointer.clone().sub(start).dot(slide) / RING_RADIUS);
    }
    const amount = roundToStep(turned, isSnapping ? SNAP.turn : TURN_STEP);
    const angle = MathUtils.clamp(from + amount, -MAX_ROTATION, MAX_ROTATION);
    return { change: { rotation: changeAxis(axis, angle) }, amount: angle - from };
  };
  return drag;
}

function startScale(view: HandleView, { center }: HandleFrame, start: Vector2, from: number) {
  const middle = toScreen(view, center);
  const grabbed = start.clone().sub(middle);
  const drag: Drag = (pointer, isSnapping) => {
    const share = pointer.clone().sub(middle).dot(grabbed) / grabbed.lengthSq();
    const step = isSnapping ? SNAP.scale : 1;
    const amount = MathUtils.clamp(
      roundToStep(from * share, step),
      Math.max(step, PERCENT.min),
      PERCENT.max,
    );
    return { change: { scale: amount }, amount };
  };
  return drag;
}

/** Starts to drag a handle of a part. */
export function startDrag(
  view: HandleView,
  frame: HandleFrame,
  axis: number | null,
  start: Vector2,
  { pose, ownRotation, ownScale }: ScenePart,
): Drag {
  if (axis === null) return startScale(view, frame, start, ownScale * 100);
  if (frame.mode === "move") return startMove(view, frame, axis, start, pose.position[axis]);
  return startTurn(view, frame, axis, start, ownRotation[axis]);
}
