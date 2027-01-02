import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { PerspectiveCamera } from "three";
import { createNavigation, type Navigation } from "./navigation";
import type { ScenePart } from "./scene";

/** Lets the user move the camera and pick parts. Goes inside the canvas. */
export function ViewNavigation({
  navigationRef,
  parts,
  openedModels,
  isAgentWorking,
  isRotating,
  onPick,
}: {
  /** Receives the moves, for the buttons outside the canvas. */
  navigationRef: RefObject<Navigation | null>;
  parts: ScenePart[];
  openedModels: number;
  /** What the agent builds from nothing stays in view, until the user moves it. */
  isAgentWorking: boolean;
  isRotating: boolean;
  onPick: (partId: string | null) => void;
}) {
  const getState = useThree((state) => state.get);
  const size = useThree((state) => state.size);
  const framedModel = useRef(0);
  const isFollowing = useRef(false);

  useLayoutEffect(() => {
    const { camera, gl, scene, invalidate } = getState();
    const created = createNavigation({
      camera: camera as PerspectiveCamera,
      canvas: gl.domElement,
      scene,
      redraw: invalidate,
      onPick,
    });
    navigationRef.current = created;
    framedModel.current = 0;
    return () => {
      navigationRef.current = null;
      created.dispose();
    };
  }, [getState, navigationRef, onPick]);

  useLayoutEffect(() => {
    isFollowing.current = isAgentWorking && (isFollowing.current || parts.length === 0);
    if (framedModel.current === openedModels) {
      navigationRef.current?.setParts(parts);
      if (isFollowing.current) navigationRef.current?.keepFramed();
      return;
    }
    framedModel.current = openedModels;
    navigationRef.current?.openView(parts);
  }, [navigationRef, parts, openedModels, isAgentWorking, onPick]);

  useEffect(() => navigationRef.current?.keepFramed(), [navigationRef, size]);

  useEffect(() => {
    if (isRotating) getState().invalidate();
  }, [getState, isRotating]);
  useFrame(({ invalidate }, delta) => {
    if (!isRotating) return;
    navigationRef.current?.rotate(delta);
    invalidate();
  });
  return null;
}
