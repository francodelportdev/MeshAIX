import type { TriedMaterial } from "../inspector/useMaterialPreview";
import type { TransformPreview } from "../inspector/useTransformPreview";
import { useMemo, useState, type RefObject } from "react";
import { Canvas } from "@react-three/fiber";
import { MathUtils } from "three";
import { useCanEdit } from "../layout/EditingContext";
import { AdaptiveResolution } from "./AdaptiveResolution";
import { DragReadout, type Readout } from "./DragReadout";
import { HandleModeButtons } from "./HandleModeButtons";
import { ModelStage } from "./ModelStage";
import { Z_UP_TO_Y_UP } from "./framing";
import { PartHandles } from "./PartHandles";
import { PartMaterial } from "./PartMaterial";
import { ModelSummary } from "./ModelSummary";
import type { Navigation } from "./navigation";
import { meshScale, type Material, type Pose, type ScenePart } from "./scene";
import { SelectionOutline } from "./SelectionOutline";
import { faithfulToneMapping } from "./toneMapping";
import { useHandleMode } from "./useHandleMode";
import { ViewButtons } from "./ViewButtons";
import { ViewNavigation } from "./ViewNavigation";

// The default of 75 degrees stretches what is near the borders.
const FIELD_OF_VIEW = 40;

const RENDERING = { toneMapping: faithfulToneMapping() };

function PartMesh({
  part: { id, geometry, pose, mirror, material },
  tried,
  isSelected,
}: {
  part: ScenePart;
  tried?: Partial<Material>;
  isSelected: boolean;
}) {
  const { color, metallic, roughness } = { ...material, ...tried };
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
      <PartMaterial geometry={geometry} color={color} metalness={metallic} roughness={roughness} />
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
  const canEdit = useCanEdit();
  const [isRotating, setIsRotating] = useState(false);
  const [handleMode, setHandleMode] = useHandleMode(canEdit);
  const [isDragging, setIsDragging] = useState(false);
  const [readout, setReadout] = useState<Readout | null>(null);
  const { parts, preview, cancel, release } = transform;
  const visibleParts = useMemo(() => parts.filter((part) => part.isVisible), [parts]);
  const selected = visibleParts.find((part) => part.id === selectedId);
  // Without its handles, a drag that was going on is cancelled.
  const adjustable = canEdit ? selected : undefined;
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
        {openedModels > 0 && <ModelStage parts={parts} />}
        <group rotation={Z_UP_TO_Y_UP}>
          {visibleParts.map((part) => (
            <PartMesh
              key={part.id}
              part={part}
              tried={triedMaterial?.partId === part.id ? triedMaterial.change : undefined}
              isSelected={part.id === selectedId}
            />
          ))}
        </group>
        <ViewNavigation
          navigationRef={navigationRef}
          parts={visibleParts.length > 0 ? visibleParts : parts}
          openedModels={openedModels}
          isAgentWorking={!canEdit}
          isRotating={isRotating && !isDragging}
          onPick={onSelect}
        />
        {adjustable && (
          <group rotation={Z_UP_TO_Y_UP}>
            <PartHandles
              mode={handleMode}
              part={adjustable}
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
      {adjustable && <HandleModeButtons mode={handleMode} onChange={setHandleMode} />}
      {readout && <DragReadout {...readout} />}
      <ViewButtons
        navigationRef={navigationRef}
        isRotating={isRotating}
        onToggleRotation={() => setIsRotating(!isRotating)}
      />
    </div>
  );
}
