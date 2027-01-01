import { useMemo } from "react";
import { Color, type Vector3 } from "three";
import { useToken } from "../theme/useToken";
import { floorGrid } from "./framing";

const VERTEX_SHADER = /* glsl */ `
  uniform float reach;
  varying vec2 fromCenter;
  varying vec3 toCamera;

  void main() {
    vec4 world = modelMatrix * vec4(position, 1.0);
    fromCenter = position.xz / reach;
    toCamera = cameraPosition - world.xyz;
    gl_Position = projectionMatrix * viewMatrix * world;
    // From below, the floor would cross in front of the model, so it goes behind everything.
    if (cameraPosition.y < 0.0) gl_Position.z = gl_Position.w;
  }
`;

const FRAGMENT_SHADER = /* glsl */ `
  uniform vec3 color;
  varying vec2 fromCenter;
  varying vec3 toCamera;

  void main() {
    float nearness = 1.0 - smoothstep(0.2, 1.0, length(fromCenter));
    // Seen from the side, the lines get so close to each other that they look like a band.
    float openness = smoothstep(0.02, 0.3, abs(normalize(toCamera).y));
    gl_FragColor = vec4(color, nearness * openness);
    #include <colorspace_fragment>
  }
`;

/** Draws the floor, with squares that suit the size of the model and fade with the distance. */
export function FloorGrid({ corners }: { corners: Vector3[] }) {
  const color = useToken("--grid");
  const { step, cells, center } = floorGrid(corners);
  const uniforms = useMemo(() => ({ color: { value: new Color() }, reach: { value: 1 } }), []);
  return (
    // Before the shadow of the model, which darkens the lines.
    <gridHelper
      args={[step * cells, cells]}
      position={center}
      renderOrder={-1}
      raycast={() => null}
    >
      <shaderMaterial
        vertexShader={VERTEX_SHADER}
        fragmentShader={FRAGMENT_SHADER}
        uniforms={uniforms}
        uniforms-color-value={color}
        uniforms-reach-value={(step * cells) / 2}
        transparent
        depthWrite={false}
      />
    </gridHelper>
  );
}
