import type { TriedMaterial } from "../inspector/useMaterialPreview";
import type { TransformPreview } from "../inspector/useTransformPreview";
import { useEffect, useMemo, useState, type RefObject } from "react";
import { Canvas } from "@react-three/fiber";
import { type BufferGeometry, MathUtils, type Texture } from "three";
import { AdaptiveResolution } from "./AdaptiveResolution";
import { DragReadout, type Readout } from "./DragReadout";
import { HandleModeButtons } from "./HandleModeButtons";
import { ModelStage } from "./ModelStage";
import { Z_UP_TO_Y_UP } from "./framing";
import { PartHandles } from "./PartHandles";
import { PartMaterial } from "./PartMaterial";
import { ModelSummary } from "./ModelSummary";
import type { Navigation } from "./navigation";
import {
  meshScale,
  textureRepeat,
  type Axis,
  type Material,
  type Pose,
  type ScenePart,
} from "./scene";
import { SelectionOutline } from "./SelectionOutline";
import { createTestGrid } from "./testGrid";
import { faithfulToneMapping } from "./toneMapping";
import { useHandleMode } from "./useHandleMode";
import { ViewButtons } from "./ViewButtons";
import { ViewNavigation } from "./ViewNavigation";

// The default of 75 degrees stretches what is near the borders.
const FIELD_OF_VIEW = 40;

const RENDERING = { toneMapping: faithfulToneMapping() };

type MaterialValues = {
  geometry: BufferGeometry;
  color: string;
  metalness: number;
  roughness: number;
};

/** Repeats the texture more on a larger part, so it keeps its real size. */
function TexturedMaterial({
  texture,
  scale,
  mirror,
  material,
}: {
  texture: Texture;
  scale: number;
  mirror: Axis[];
  material: MaterialValues;
}) {
  const map = useMemo(() => {
    const copy = texture.clone();
    copy.repeat.set(...textureRepeat(scale, mirror));
    return copy;
  }, [texture, scale, mirror]);
  useEffect(() => () => map.dispose(), [map]);
  return <PartMaterial {...material} map={map} />;
}

function PartMesh({
  part: { id, geometry, pose, mirror, material },
  tried,
  texture,
  isSelected,
}: {
  part: ScenePart;
  tried?: Partial<Material>;
  texture: Texture | null;
  isSelected: boolean;
}) {
  const { color, metallic, roughness } = { ...material, ...tried };
  const values = { geometry, color, metalness: metallic, roughness };
  return (
    <mesh
      name={id}
      geometry={geometry}
      position={pose.position}
      rotation={pose.rotation.map(MathUtils.degToRad) as Pose["rotation"]}
      scale={meshScale(pose.scale, mirror)}
      castShadow
      receiveShadow
    >
      {texture ? (
        <TexturedMaterial texture={texture} scale={pose.scale} mirror={mirror} material={values} />
      ) : (
        <PartMaterial {...values} />
      )}
      {isSelected && <SelectionOutline geometry={geometry} />}
    </mesh>
  );
}

/** Shows the model and lets the user look around it and pick a part. */
export function Viewer({
  navigationRef,
  transform,
  triedMaterial,
  openedModels,
  selectedId,
  onSelect,
}: {
  /** Receives the moves of the camera, for what is outside the view. */
  navigationRef: RefObject<Navigation | null>;
  /** The parts, and how a drag of the handles changes them. */
  transform: TransformPreview;
  /** Apart from the parts, so trying one does not draw the shadows again. */
  triedMaterial: TriedMaterial | null;
  /** Changes when another model opens, to frame it. */
  openedModels: number;
  selectedId: string | null;
  onSelect: (partId: string | null) => void;
}) {
  const [testGrid] = useState(() => (import.meta.env.VITE_TEST_GRID ? createTestGrid() : null));
  const [isRotating, setIsRotating] = useState(false);
  const [handleMode, setHandleMode] = useHandleMode();
  const [isDragging, setIsDragging] = useState(false);
  const [readout, setReadout] = useState<Readout | null>(null);
  const { parts, preview, cancel, release } = transform;
  const visibleParts = useMemo(() => parts.filter((part) => part.isVisible), [parts]);
  const selected = visibleParts.find((part) => part.id === selectedId);
  const endDrag = (isCancelled: boolean) => {
    setIsDragging(false);
    setReadout(null);
    if (isCancelled) cancel();
    else release();
  };
  return (
    // Without the wrapper, the canvas would keep the panels from getting narrower.
    <div className="absolute inset-0">
      <Canvas
        frameloop="demand"
        shadows="percentage"
        gl={RENDERING}
        camera={{ fov: FIELD_OF_VIEW }}
      >
        <ModelStage parts={parts} />
        <group rotation={Z_UP_TO_Y_UP}>
          {visibleParts.map((part) => (
            <PartMesh
              key={part.id}
              part={part}
              tried={triedMaterial?.partId === part.id ? triedMaterial.change : undefined}
              texture={testGrid}
              isSelected={part.id === selectedId}
            />
          ))}
        </group>
        <ViewNavigation
          navigationRef={navigationRef}
          parts={visibleParts}
          openedModels={openedModels}
          isRotating={isRotating && !isDragging}
          onPick={onSelect}
        />
        {selected && (
          <group rotation={Z_UP_TO_Y_UP}>
            <PartHandles
              mode={handleMode}
              part={selected}
              parts={parts}
              onStart={() => setIsDragging(true)}
              onDrag={(partId, axis, { change, amount }, pointer) => {
                preview(partId, change);
                setReadout({ mode: handleMode, axis, amount, pointer });
              }}
              onEnd={endDrag}
            />
          </group>
        )}
        <AdaptiveResolution key={openedModels} model={visibleParts} />
      </Canvas>
      <ModelSummary parts={parts} />
      {selected && <HandleModeButtons mode={handleMode} onChange={setHandleMode} />}
      {readout && <DragReadout {...readout} />}
      <ViewButtons
        navigationRef={navigationRef}
        isRotating={isRotating}
        onToggleRotation={() => setIsRotating(!isRotating)}
      />
    </div>
  );
}
