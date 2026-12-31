import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useRef } from "react";
import { Matrix4 } from "three";
import { createAdaptiveScale } from "./adaptiveScale";

const LOWEST_SCALE = 0.5;
/** Pixels per point. With fewer, a common screen would look blurry. */
const LOWEST_RATIO = 0.75;

/** Lowers the resolution while moving is slow. Goes after what moves the camera. */
export function AdaptiveResolution({ model }: { model: unknown }) {
  const getState = useThree((state) => state.get);
  const control = useRef(createAdaptiveScale());
  const lastCamera = useRef(new Matrix4());
  const lastModel = useRef(model);

  useEffect(
    () => () => {
      const { gl, viewport } = getState();
      gl.setPixelRatio(viewport.dpr);
    },
    [getState],
  );

  useFrame(({ gl, camera, viewport, invalidate }) => {
    camera.updateMatrixWorld();
    const hasMoved = !lastCamera.current.equals(camera.matrixWorld) || lastModel.current !== model;
    lastCamera.current.copy(camera.matrixWorld);
    lastModel.current = model;

    const lowest = Math.min(1, Math.max(LOWEST_SCALE, LOWEST_RATIO / viewport.dpr));
    const plan = control.current.nextFrame(performance.now(), hasMoved, lowest);
    // Changing it erases the canvas, but the frame is drawn right after, before it is shown.
    gl.setPixelRatio(viewport.dpr * plan.scale);
    if (plan.needsAnother) invalidate();
  });
  return null;
}
