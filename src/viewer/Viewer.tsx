import { useEffect, useMemo, useRef, useState } from "react";
import { Canvas } from "@react-three/fiber";
import { MathUtils, type Texture } from "three";
import { FloorGrid } from "./FloorGrid";
import { Z_UP_TO_Y_UP } from "./framing";
import { ModelSummary } from "./ModelSummary";
import type { Navigation } from "./navigation";
import { partColor } from "./partColor";
import { meshScale, textureRepeat, type Axis, type Pose, type ScenePart } from "./scene";
import { SelectionOutline } from "./SelectionOutline";
import { createTestGrid } from "./testGrid";
import { ViewButtons } from "./ViewButtons";
import { ViewNavigation } from "./ViewNavigation";

// The default of 75 degrees stretches what is near the borders.
const FIELD_OF_VIEW = 40;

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
  part: { id, geometry, pose, mirror },
  color,
  texture,
  isSelected,
}: {
  part: ScenePart;
  color: string;
  texture: Texture | null;
  isSelected: boolean;
}) {
  return (
    <mesh
      name={id}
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
      {isSelected && <SelectionOutline geometry={geometry} />}
    </mesh>
  );
}

/** Shows the model and lets the user look around it and pick a part. */
export function Viewer({
  parts,
  openedModels,
  selectedId,
  onSelect,
}: {
  parts: ScenePart[];
  /** Changes when another model opens, to frame it. */
  openedModels: number;
  selectedId: string | null;
  onSelect: (partId: string | null) => void;
}) {
  const [testGrid] = useState(() => (import.meta.env.VITE_TEST_GRID ? createTestGrid() : null));
  const [isRotating, setIsRotating] = useState(false);
  const navigationRef = useRef<Navigation>(null);
  return (
    // Without the wrapper, the canvas would keep the panels from getting narrower.
    <div className="absolute inset-0">
      <Canvas frameloop="demand" camera={{ fov: FIELD_OF_VIEW }}>
        <ambientLight intensity={0.6} />
        <directionalLight position={[3, 5, 4]} intensity={2} />
        <FloorGrid parts={parts} />
        <group rotation={Z_UP_TO_Y_UP}>
          {parts.map((part, index) => (
            <PartMesh
              key={part.id}
              part={part}
              color={partColor(index)}
              texture={testGrid}
              isSelected={part.id === selectedId}
            />
          ))}
        </group>
        <ViewNavigation
          navigationRef={navigationRef}
          parts={parts}
          openedModels={openedModels}
          isRotating={isRotating}
          onPick={onSelect}
        />
      </Canvas>
      <ModelSummary parts={parts} />
      <ViewButtons
        navigationRef={navigationRef}
        isRotating={isRotating}
        onToggleRotation={() => setIsRotating(!isRotating)}
      />
    </div>
  );
}
