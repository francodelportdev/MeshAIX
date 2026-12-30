import { useEffect, useMemo, useRef, useState } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import { MathUtils, type BufferGeometry, type Group, type Texture } from "three";
import { partColor } from "./partColor";
import { meshScale, textureRepeat, type Axis, type Pose, type ScenePart } from "./scene";
import { createTestGrid } from "./testGrid";

const Z_UP_TO_Y_UP: [number, number, number] = [-Math.PI / 2, 0, 0];

/** Repeats the texture more on a larger part, so it keeps its real size. */
function TexturedMaterial({
  texture,
  scale,
  mirror,
  color,
}: {
  texture: Texture;
  scale: number;
  mirror: Axis[];
  color: string;
}) {
  const map = useMemo(() => {
    const copy = texture.clone();
    copy.repeat.set(...textureRepeat(scale, mirror));
    return copy;
  }, [texture, scale, mirror]);
  useEffect(() => () => map.dispose(), [map]);
  return <meshStandardMaterial color={color} map={map} />;
}

function PartMesh({
  geometry,
  pose,
  mirror,
  color,
  texture,
}: {
  geometry: BufferGeometry;
  pose: Pose;
  mirror: Axis[];
  color: string;
  texture: Texture | null;
}) {
  return (
    <mesh
      geometry={geometry}
      position={pose.position}
      rotation={pose.rotation.map(MathUtils.degToRad) as Pose["rotation"]}
      scale={meshScale(pose.scale, mirror)}
    >
      {texture ? (
        <TexturedMaterial texture={texture} scale={pose.scale} mirror={mirror} color={color} />
      ) : (
        <meshStandardMaterial color={color} />
      )}
    </mesh>
  );
}

function SpinningModel({ parts, texture }: { parts: ScenePart[]; texture: Texture | null }) {
  const group = useRef<Group>(null);
  useFrame((_, delta) => {
    if (group.current) group.current.rotation.z += delta * 0.6;
  });
  return (
    <group rotation={Z_UP_TO_Y_UP}>
      <group ref={group}>
        {parts.map((part, index) => (
          <PartMesh
            key={part.id}
            geometry={part.geometry}
            pose={part.pose}
            mirror={part.mirror}
            color={partColor(index)}
            texture={texture}
          />
        ))}
      </group>
    </group>
  );
}

/** Shows the model. */
export function Viewer({ parts }: { parts: ScenePart[] }) {
  const [testGrid] = useState(() => (import.meta.env.VITE_TEST_GRID ? createTestGrid() : null));
  return (
    // Without the wrapper, the canvas would keep the panels from getting narrower.
    <div className="absolute inset-0">
      <Canvas camera={{ position: [0, 1.5, 2.5] }}>
        <ambientLight intensity={0.6} />
        <directionalLight position={[3, 5, 4]} intensity={2} />
        <SpinningModel parts={parts} texture={testGrid} />
      </Canvas>
    </div>
  );
}
