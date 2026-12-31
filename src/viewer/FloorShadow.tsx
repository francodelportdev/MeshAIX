import { useThree } from "@react-three/fiber";
import { useEffect, useLayoutEffect, useMemo } from "react";
import type { Sphere } from "three";
import { createContactShadow, FLOOR_SHADOW, type Caster } from "./contactShadow";

const OPACITY = 0.75;
/** How high a part still shades the floor, as a share of the size of the model. */
const REACH = 0.45;
/** Room for the blur around the model. */
const MARGIN = 1.35;

const VERTEX_SHADER = /* glsl */ `
  varying vec2 spot;

  void main() {
    // The image is seen from below, so its front and back are swapped.
    spot = vec2(uv.x, 1.0 - uv.y);
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const FRAGMENT_SHADER = /* glsl */ `
  uniform sampler2D image;
  uniform float opacity;
  varying vec2 spot;

  void main() {
    gl_FragColor = vec4(0.0, 0.0, 0.0, texture2D(image, spot).r * opacity);
  }
`;

/** Darkens the floor where the model touches it, so it does not seem to float. */
export function FloorShadow({ bounds, casters }: { bounds: Sphere; casters: Caster[] }) {
  const gl = useThree((state) => state.gl);
  const invalidate = useThree((state) => state.invalidate);
  const shadow = useMemo(() => createContactShadow(gl), [gl]);
  useEffect(() => () => shadow.dispose(), [shadow]);

  const { center, radius } = bounds;
  const size = radius * 2 * MARGIN;
  useLayoutEffect(() => {
    shadow.draw(casters, center, size, radius * 2 * REACH);
    invalidate();
  }, [shadow, casters, center, size, radius, invalidate]);

  const uniforms = useMemo(
    () => ({ image: { value: shadow.texture }, opacity: { value: OPACITY } }),
    [shadow],
  );
  return (
    <mesh
      name={FLOOR_SHADOW}
      position={[center.x, 0, center.z]}
      rotation={[-Math.PI / 2, 0, 0]}
      scale={size}
      raycast={() => null}
    >
      <planeGeometry />
      <shaderMaterial
        key={shadow.texture.uuid}
        vertexShader={VERTEX_SHADER}
        fragmentShader={FRAGMENT_SHADER}
        uniforms={uniforms}
        transparent
        depthWrite={false}
      />
    </mesh>
  );
}
