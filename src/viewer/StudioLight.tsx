import { useThree } from "@react-three/fiber";
import { useLayoutEffect, useRef } from "react";
import { Vector3, type DirectionalLight, type Sphere } from "three";
import { createNearStudio, NEAR_STUDIO } from "./nearStudio";
import { createStudio } from "./studio";

const KEY_DIRECTION = new Vector3(-0.55, 1, 0.75).normalize();
const KEY_INTENSITY = 2;
const SHADOW_PIXELS = 2048;
/** How far the edge of a shadow spreads, in pixels of its map. */
const SHADOW_SOFTNESS = 2;

/**
 * Lights the model as in a photo studio, without tinting its colors.
 *
 * The shadows are drawn again only when `model` changes, not when the camera moves.
 */
export function StudioLight({ bounds, model }: { bounds: Sphere; model: unknown }) {
  const getState = useThree((state) => state.get);
  const keyRef = useRef<DirectionalLight>(null);

  useLayoutEffect(() => {
    const { gl, scene } = getState();
    const studio = createStudio(gl);
    const nearStudio = createNearStudio(gl);
    scene.environment = studio;
    NEAR_STUDIO.value = nearStudio;
    return () => {
      scene.environment = null;
      NEAR_STUDIO.value = null;
      studio.dispose();
      nearStudio.dispose();
    };
  }, [getState]);

  const { center, radius } = bounds;
  useLayoutEffect(() => {
    const key = keyRef.current;
    if (!key) return;
    key.position.copy(center).addScaledVector(KEY_DIRECTION, radius * 2);
    key.target.position.copy(center);
    key.target.updateMatrixWorld();
    const { shadow } = key;
    Object.assign(shadow.camera, {
      left: -radius,
      right: radius,
      top: radius,
      bottom: -radius,
      near: radius,
      far: radius * 3,
    });
    shadow.camera.updateProjectionMatrix();
    // Moves the lookup off the surface by about a pixel, or a curve would shade itself in stripes.
    shadow.normalBias = (3 * radius) / SHADOW_PIXELS;
    shadow.needsUpdate = true;
  }, [center, radius, model]);

  return (
    <directionalLight
      ref={keyRef}
      intensity={KEY_INTENSITY}
      castShadow
      shadow-mapSize={[SHADOW_PIXELS, SHADOW_PIXELS]}
      shadow-radius={SHADOW_SOFTNESS}
      shadow-bias={-0.0002}
      shadow-autoUpdate={false}
    />
  );
}
