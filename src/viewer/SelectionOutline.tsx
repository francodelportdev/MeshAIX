import { useThree } from "@react-three/fiber";
import { useEffect, useMemo } from "react";
import {
  BufferAttribute,
  Color,
  InstancedBufferGeometry,
  InstancedInterleavedBuffer,
  InterleavedBufferAttribute,
  Vector2,
  type BufferGeometry,
} from "three";
import { useToken } from "../theme/useToken";
import { findEdges } from "./edges";

const WIDTH = 2;

const VERTEX_SHADER = /* glsl */ `
  attribute vec3 start;
  attribute vec3 end;
  attribute vec3 side;
  attribute vec3 otherSide;
  uniform vec2 viewSize;
  uniform float width;

  void main() {
    vec4 from = modelViewMatrix * vec4(start, 1.0);
    vec4 to = modelViewMatrix * vec4(end, 1.0);
    bool isFacing = dot(normalMatrix * side, from.xyz) < 0.0;
    bool isOtherFacing = dot(normalMatrix * otherSide, from.xyz) <= 0.0;
    float near = projectionMatrix[3][2] / (projectionMatrix[2][2] - 1.0);
    bool isBehind = min(from.z, to.z) > -near;
    if (isFacing == isOtherFacing || isBehind) {
      gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
      return;
    }
    // The part behind the camera would turn the line around.
    if (from.z > -near) from = mix(to, from, (-near - to.z) / (from.z - to.z));
    if (to.z > -near) to = mix(from, to, (-near - from.z) / (to.z - from.z));

    // Closer to the camera without moving on screen, so the surface does not hide it.
    from.xyz *= 0.999;
    to.xyz *= 0.999;
    vec4 clipFrom = projectionMatrix * from;
    vec4 clipTo = projectionMatrix * to;
    vec2 along = (clipTo.xy / clipTo.w - clipFrom.xy / clipFrom.w) * viewSize;
    along = length(along) > 0.0 ? normalize(along) : vec2(1.0, 0.0);
    vec2 offset = vec2(-along.y, along.x) * position.y + along * (position.x * 2.0 - 1.0);
    gl_Position = position.x < 0.5 ? clipFrom : clipTo;
    gl_Position.xy += offset * width / viewSize * gl_Position.w;
  }
`;

const FRAGMENT_SHADER = /* glsl */ `
  uniform vec3 color;

  void main() {
    gl_FragColor = vec4(color, 1.0);
    #include <colorspace_fragment>
  }
`;

/** Makes a flat strip for each edge. Lines of WebGL are always 1 pixel wide. */
function createStrips(geometry: BufferGeometry): InstancedBufferGeometry {
  const positions = geometry.getAttribute("position").array as Float32Array;
  const { ends, sides } = findEdges(positions, geometry.index?.array as Uint32Array);
  const strips = new InstancedBufferGeometry();
  const corners = new Float32Array([0, -1, 0, 1, -1, 0, 1, 1, 0, 0, 1, 0]);
  strips.setAttribute("position", new BufferAttribute(corners, 3));
  strips.setIndex([0, 1, 2, 0, 2, 3]);
  const endBuffer = new InstancedInterleavedBuffer(ends, 6);
  strips.setAttribute("start", new InterleavedBufferAttribute(endBuffer, 3, 0));
  strips.setAttribute("end", new InterleavedBufferAttribute(endBuffer, 3, 3));
  const sideBuffer = new InstancedInterleavedBuffer(sides, 6);
  strips.setAttribute("side", new InterleavedBufferAttribute(sideBuffer, 3, 0));
  strips.setAttribute("otherSide", new InterleavedBufferAttribute(sideBuffer, 3, 3));
  strips.instanceCount = ends.length / 6;
  return strips;
}

/** Draws the outline and the sharp edges of a mesh. Goes inside it, to share its place. */
export function SelectionOutline({ geometry }: { geometry: BufferGeometry }) {
  const color = useToken("--selection");
  const size = useThree((state) => state.size);
  const strips = useMemo(() => createStrips(geometry), [geometry]);
  useEffect(() => () => strips.dispose(), [strips]);
  const uniforms = useMemo(
    () => ({
      color: { value: new Color() },
      viewSize: { value: new Vector2(1, 1) },
      width: { value: WIDTH },
    }),
    [],
  );
  return (
    // The strips are placed by the shader, so Three.js cannot tell whether they are in view.
    <mesh geometry={strips} frustumCulled={false} raycast={() => null}>
      <shaderMaterial
        vertexShader={VERTEX_SHADER}
        fragmentShader={FRAGMENT_SHADER}
        uniforms={uniforms}
        uniforms-color-value={color}
        uniforms-viewSize-value={[size.width, size.height]}
      />
    </mesh>
  );
}
