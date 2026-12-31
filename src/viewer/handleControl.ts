import { Vector2 } from "three";
import {
  findHandle,
  handleLines,
  startDrag,
  type Drag,
  type DragResult,
  type HandleFrame,
  type HandleView,
} from "./handles";
import type { ScenePart } from "./scene";

/** The handles that are on screen now. */
export interface ShownHandles {
  part: ScenePart;
  frame: HandleFrame;
}

interface HandleControlOptions {
  canvas: HTMLElement;
  getView: () => HandleView;
  getHandles: () => ShownHandles;
  isSnapKey: (event: KeyboardEvent | PointerEvent) => boolean;
  /** Gets the handle under the pointer, or undefined when there is none. */
  onHover: (axis: number | null | undefined) => void;
  onStart: (axis: number | null) => void;
  onDrag: (result: DragResult, pointer: Vector2) => void;
  onEnd: (isCancelled: boolean) => void;
}

interface ActiveDrag {
  axis: number | null;
  start: Vector2;
  pointer: Vector2;
  /** Missing until the first move. */
  follow?: Drag;
}

/** Connects the mouse to the handles, before the camera and the selection get it. */
export function createHandleControl(options: HandleControlOptions): { dispose: () => void } {
  const { canvas, getView, getHandles, isSnapKey, onHover, onStart, onDrag, onEnd } = options;
  let active: ActiveDrag | null = null;

  const pointerOnView = ({ clientX, clientY }: PointerEvent) => {
    const { left, top } = canvas.getBoundingClientRect();
    return new Vector2(clientX - left, clientY - top);
  };
  const findUnder = (pointer: Vector2) => {
    const view = getView();
    return findHandle(handleLines(view, getHandles().frame), pointer);
  };
  const follow = (isSnapping: boolean) => {
    if (!active) return;
    // At the first move, the engine already has what was being typed in the inspector.
    if (!active.follow) {
      const { part, frame } = getHandles();
      active.follow = startDrag(getView(), frame, active.axis, active.start, part);
    }
    const result = active.follow(active.pointer, isSnapping);
    if (result) onDrag(result, active.pointer);
  };
  const finish = (isCancelled: boolean) => {
    active = null;
    canvas.style.cursor = "";
    onHover(undefined);
    onEnd(isCancelled);
  };

  const handlePress = (event: PointerEvent) => {
    if (active) {
      event.stopImmediatePropagation();
      return;
    }
    if (event.button !== 0) return;
    const pointer = pointerOnView(event);
    const handle = findUnder(pointer);
    if (!handle) return;
    event.stopImmediatePropagation();
    canvas.setPointerCapture(event.pointerId);
    canvas.style.cursor = "grabbing";
    active = { axis: handle.axis, start: pointer, pointer };
    onStart(handle.axis);
  };
  const handleMove = (event: PointerEvent) => {
    if (!active) {
      const handle = event.buttons === 0 ? findUnder(pointerOnView(event)) : null;
      canvas.style.cursor = handle ? "grab" : "";
      onHover(handle?.axis);
      return;
    }
    event.stopImmediatePropagation();
    // The button may have been released where the app could not see it.
    if (event.buttons === 0) {
      finish(false);
      return;
    }
    active.pointer = pointerOnView(event);
    follow(isSnapKey(event));
  };
  const handleRelease = (event: PointerEvent) => {
    if (!active) return;
    event.stopImmediatePropagation();
    if (event.button === 0) finish(false);
  };
  const handleInterruption = () => {
    if (active) finish(true);
  };
  const handleLeave = () => {
    if (!active) onHover(undefined);
  };
  const handleWheel = (event: WheelEvent) => {
    if (!active) return;
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  // Undoing or deleting in the middle of a drag would leave it without its part.
  const handleKey = (event: KeyboardEvent) => {
    if (!active) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (event.key === "Escape") finish(true);
    else if (active.follow) follow(isSnapKey(event));
  };

  const listeners = new AbortController();
  const { signal } = listeners;
  const first = { capture: true, signal };
  canvas.addEventListener("pointerdown", handlePress, first);
  canvas.addEventListener("pointermove", handleMove, first);
  canvas.addEventListener("pointerup", handleRelease, first);
  canvas.addEventListener("pointercancel", handleInterruption, first);
  canvas.addEventListener("pointerleave", handleLeave, first);
  canvas.addEventListener("wheel", handleWheel, { ...first, passive: false });
  window.addEventListener("keydown", handleKey, first);
  window.addEventListener("keyup", handleKey, first);

  return {
    dispose: () => {
      listeners.abort();
      canvas.style.cursor = "";
      if (active) finish(true);
    },
  };
}
