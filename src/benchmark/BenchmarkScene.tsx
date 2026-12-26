import { useFrame } from "@react-three/fiber";
import { PART_COUNT, type BenchmarkLevel } from "./levels";

const COLUMNS = 10;
const ROWS = PART_COUNT / COLUMNS;
const SPACING = 1.5;
const CAMERA_DISTANCE = 13;
const CAMERA_HEIGHT = 6;

function partPosition(index: number): [number, number, number] {
  const column = index % COLUMNS;
  const row = Math.floor(index / COLUMNS);
  return [(column - (COLUMNS - 1) / 2) * SPACING, 0, (row - (ROWS - 1) / 2) * SPACING];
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

/** Renders separate PBR parts whose triangles add up to the given level. */
export function BenchmarkScene({ level }: { level: BenchmarkLevel }) {
  return (
    <>
      <ambientLight intensity={0.6} />
      <directionalLight position={[5, 10, 5]} intensity={2} />
      <directionalLight position={[-5, 4, -5]} intensity={1} />
      {Array.from({ length: PART_COUNT }, (_, index) => (
        <mesh key={index} position={partPosition(index)}>
          <torusGeometry args={[0.45, 0.2, level.radialSegments, level.tubularSegments]} />
          <meshStandardMaterial
            color={`hsl(${(index * 360) / PART_COUNT}, 60%, 55%)`}
            metalness={0.3}
            roughness={0.5}
          />
        </mesh>
      ))}
      <OrbitingCamera />
    </>
  );
}
