import {
  MOUSE,
  Raycaster,
  Vector2,
  Vector3,
  type Intersection,
  type PerspectiveCamera,
  type Scene,
} from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { fitDistance, modelCorners, sphereAround } from "./framing";
import type { ScenePart } from "./scene";

const OPENING_DIRECTION = new Vector3(0.6, 0.5, 1).normalize();
const BUTTON_ZOOM = 0.8;
const WHEEL_ZOOM_SPEED = 0.0015;
const MAX_WHEEL_STEP = 200;
const WHEEL_LINE_HEIGHT = 16;
/** In pixels, the space around a framed model. The buttons are in the one above. */
const FRAME_MARGIN = { x: 24, y: 68 };
const MIN_CLICK_DRAG = 5;
const MAX_ROTATION_STEP = 0.1;

/** What the user can do with the camera and the model from the 3D view. */
export interface Navigation {
  zoomIn: () => void;
  zoomOut: () => void;
  /** Frames the whole model without turning the view. */
  fitView: () => void;
  /** Frames one part without turning the view. */
  framePart: (part: ScenePart) => void;
  /** Frames the model as when it was just opened. */
  openView: (parts: ScenePart[]) => void;
  /** Keeps the limits of the camera right after an edit, without moving it. */
  setParts: (parts: ScenePart[]) => void;
  /** Frames the model again if the user has not moved the view since it was framed. */
  handleResize: () => void;
  /** Turns the view a bit. Goes in the loop while the auto-rotation is on. */
  rotate: (seconds: number) => void;
  dispose: () => void;
}

interface NavigationOptions {
  camera: PerspectiveCamera;
  canvas: HTMLElement;
  scene: Scene;
  /** Draws the view again. */
  redraw: () => void;
  /** Gets the part under a click, or null for the background. */
  onPick: (partId: string | null) => void;
}

/** Moves a camera and its target towards a point, which stays in its place on screen. */
export function zoomToward(position: Vector3, target: Vector3, point: Vector3, scale: number) {
  position.lerp(point, 1 - scale);
  target.lerp(point, 1 - scale);
}

/** How much closer the wheel takes the camera, as a scale of its distance. */
export function wheelScale({ deltaY, deltaMode }: Pick<WheelEvent, "deltaY" | "deltaMode">) {
  const pixels = deltaMode === WheelEvent.DOM_DELTA_LINE ? deltaY * WHEEL_LINE_HEIGHT : deltaY;
  const step = Math.max(-MAX_WHEEL_STEP, Math.min(MAX_WHEEL_STEP, pixels));
  return Math.exp(step * WHEEL_ZOOM_SPEED);
}

/** Connects the mouse to the camera, and gives the same moves to the buttons. */
export function createNavigation(options: NavigationOptions): Navigation {
  const { camera, canvas, scene, redraw, onPick } = options;
  const controls = new OrbitControls(camera, canvas);
  controls.mouseButtons = { LEFT: MOUSE.ROTATE, MIDDLE: MOUSE.PAN, RIGHT: MOUSE.PAN };
  // Its own zoom goes through the model instead of stopping at its surface.
  controls.enableZoom = false;

  const raycaster = new Raycaster();
  let parts: ScenePart[] = [];
  let radius = 1;
  let isFramed = false;
  let pressed: Vector2 | null = null;

  const applyMove = () => {
    const distance = camera.position.distanceTo(controls.target);
    camera.near = distance / 100;
    camera.far = distance + radius * 20;
    camera.updateProjectionMatrix();
    controls.update();
    redraw();
  };

  const findHit = (pointer: Vector2): Intersection | undefined => {
    camera.updateMatrixWorld();
    raycaster.setFromCamera(pointer, camera);
    return raycaster.intersectObjects(scene.children)[0];
  };

  const pointerOnView = ({ clientX, clientY }: MouseEvent) => {
    const { left, top, width, height } = canvas.getBoundingClientRect();
    return new Vector2(((clientX - left) / width) * 2 - 1, 1 - ((clientY - top) / height) * 2);
  };

  const zoomAt = (pointer: Vector2, scale: number) => {
    const hit = findHit(pointer);
    const forward = camera.getWorldDirection(new Vector3());
    const depth = controls.target.clone().sub(camera.position).dot(forward);
    const { origin, direction } = raycaster.ray;
    const point =
      hit?.point ??
      direction
        .clone()
        .multiplyScalar(depth / direction.dot(forward))
        .add(origin);
    const nearest = (radius * 0.02) / camera.position.distanceTo(point);
    const farthest = (radius * 20) / camera.position.distanceTo(controls.target);
    // Past a limit, the view stays where it is instead of jumping back to it.
    const limited =
      scale < 1 ? Math.max(scale, Math.min(1, nearest)) : Math.min(scale, Math.max(1, farthest));
    zoomToward(camera.position, controls.target, point, limited);
    isFramed = false;
    applyMove();
  };

  const frame = (direction: Vector3, shown = parts) => {
    const corners = modelCorners(shown);
    if (corners.length === 0 || canvas.clientHeight === 0) return;
    const { clientWidth: width, clientHeight: height } = canvas;
    const tangent = Math.tan((camera.fov * Math.PI) / 360);
    const lens = {
      horizontal: (tangent * Math.max(1, width - 2 * FRAME_MARGIN.x)) / height,
      vertical: (tangent * Math.max(1, height - 2 * FRAME_MARGIN.y)) / height,
    };
    const { center } = sphereAround(corners);
    controls.target.copy(center);
    camera.position.copy(center).add(direction);
    camera.lookAt(center);
    const distance = fitDistance(corners, center, camera.quaternion, lens);
    camera.position.copy(center).addScaledVector(direction, distance);
    isFramed = shown === parts;
    applyMove();
  };

  const currentDirection = () => camera.position.clone().sub(controls.target).normalize();
  const fitView = () => frame(currentDirection());

  const setParts = (current: ScenePart[]) => {
    parts = current;
    const corners = modelCorners(parts);
    if (corners.length === 0) return;
    radius = sphereAround(corners).radius;
  };

  const handleWheel = (event: WheelEvent) => {
    event.preventDefault();
    zoomAt(pointerOnView(event), wheelScale(event));
  };
  const handlePress = (event: PointerEvent) => {
    pressed = event.button === 0 ? new Vector2(event.clientX, event.clientY) : null;
  };
  const handleRelease = (event: PointerEvent) => {
    const start = pressed;
    pressed = null;
    if (!start || event.button !== 0) return;
    if (start.distanceTo(new Vector2(event.clientX, event.clientY)) >= MIN_CLICK_DRAG) return;
    onPick(findHit(pointerOnView(event))?.object.name ?? null);
  };
  const handleDrag = () => {
    isFramed = false;
  };

  controls.addEventListener("change", redraw);
  controls.addEventListener("start", handleDrag);
  canvas.addEventListener("wheel", handleWheel, { passive: false });
  canvas.addEventListener("pointerdown", handlePress);
  canvas.addEventListener("pointerup", handleRelease);

  return {
    zoomIn: () => zoomAt(new Vector2(), BUTTON_ZOOM),
    zoomOut: () => zoomAt(new Vector2(), 1 / BUTTON_ZOOM),
    fitView,
    framePart: (part) => frame(currentDirection(), [part]),
    openView: (current) => {
      setParts(current);
      frame(OPENING_DIRECTION);
    },
    setParts,
    handleResize: () => {
      if (isFramed) fitView();
    },
    rotate: (seconds) => {
      controls.autoRotate = true;
      // After a pause, the time since the last frame would make the view jump.
      controls.update(Math.min(seconds, MAX_ROTATION_STEP));
      controls.autoRotate = false;
    },
    dispose: () => {
      canvas.removeEventListener("wheel", handleWheel);
      canvas.removeEventListener("pointerdown", handlePress);
      canvas.removeEventListener("pointerup", handleRelease);
      controls.dispose();
    },
  };
}
