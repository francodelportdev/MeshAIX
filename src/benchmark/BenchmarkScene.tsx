import { flushSync, useFrame } from "@react-three/fiber";
import { useEffect, useMemo, useState } from "react";
import { MathUtils, TorusGeometry } from "three";
import { Z_UP_TO_Y_UP } from "../viewer/framing";
import { AdaptiveResolution } from "../viewer/AdaptiveResolution";
import { ModelStage } from "../viewer/ModelStage";
import { PartMaterial } from "../viewer/PartMaterial";
import type { Pose, ScenePart } from "../viewer/scene";
import { PART_COUNT, type BenchmarkLevel } from "./levels";

const COLUMNS = 10;
const ROWS = PART_COUNT / COLUMNS;
const SPACING = 1.5;
const RING_RADIUS = 0.45;
const TUBE_RADIUS = 0.2;
const CAMERA_DISTANCE = 13;
const CAMERA_HEIGHT = 6;
const DRAG_DISTANCE = 0.5;

function partPose(index: number, dragged: number): Pose {
  const column = index % COLUMNS;
  const row = Math.floor(index / COLUMNS);
  const x = (column - (COLUMNS - 1) / 2) * SPACING + (index === 0 ? dragged : 0);
  const y = (row - (ROWS - 1) / 2) * SPACING;
  return { position: [x, y, RING_RADIUS + TUBE_RADIUS], rotation: [90, 0, 0], scale: 1 };
}

function OrbitingCamera() {
  useFrame(({ camera, clock }) => {
    const angle = clock.elapsedTime * 0.5;
    camera.position.set(
      Math.sin(angle) * CAMERA_DISTANCE,
      CAMERA_HEIGHT,
      Math.cos(angle) * CAMERA_DISTANCE,
    );
    camera.lookAt(0, 0, 0);
  });
  return null;
}

/** Renders separate PBR parts, with the lights and the floor of the viewer. */
export function BenchmarkScene({ level }: { level: BenchmarkLevel }) {
  const { radialSegments, tubularSegments, isDragging } = level;
  const [dragged, setDragged] = useState(0);
  useFrame(({ clock }) => {
    if (!isDragging) return;
    // Otherwise the measure could end before the shadows of the new position are drawn.
    flushSync(() => setDragged(Math.sin(clock.elapsedTime * 2) * DRAG_DISTANCE));
  });

  const geometry = useMemo(
    () => new TorusGeometry(RING_RADIUS, TUBE_RADIUS, radialSegments, tubularSegments),
    [radialSegments, tubularSegments],
  );
  useEffect(() => () => geometry.dispose(), [geometry]);

  const parts = useMemo(
    () =>
      Array.from({ length: PART_COUNT }, (_, index) => ({
        id: `part-${index}`,
        geometry,
        pose: partPose(index, dragged),
        mirror: [],
        isVisible: true,
      })) as unknown as ScenePart[],
    [geometry, dragged],
  );
  return (
    <>
      <ModelStage parts={parts} />
      <group rotation={Z_UP_TO_Y_UP}>
        {parts.map(({ id, pose }, index) => (
          <mesh
            key={id}
            geometry={geometry}
            position={pose.position}
            rotation={pose.rotation.map(MathUtils.degToRad) as Pose["rotation"]}
            castShadow
            receiveShadow
          >
            <PartMaterial
              geometry={geometry}
              color={`hsl(${(index * 360) / PART_COUNT}, 60%, 55%)`}
              metalness={0.3}
              roughness={0.5}
            />
          </mesh>
        ))}
      </group>
      <OrbitingCamera />
      {!import.meta.env.VITE_FULL_RESOLUTION && (
        <AdaptiveResolution key={JSON.stringify(level)} model={parts} />
      )}
    </>
  );
}
