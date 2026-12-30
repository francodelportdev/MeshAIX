import { useEffect, useMemo, useRef, useState } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import { MathUtils, type BufferGeometry, type Group, type Texture } from "three";
import { EXAMPLES, type Example, type ExampleChange } from "./examples";
import {
  meshScale,
  textureRepeat,
  type Axis,
  type PartUpdate,
  type Pose,
  type ScenePart,
} from "./scene";
import { createTestGrid } from "./testGrid";
import { useScene, type SceneView } from "./useScene";

const Z_UP_TO_Y_UP: [number, number, number] = [-Math.PI / 2, 0, 0];

// Tells the parts apart until they have materials.
const PART_COLORS = ["#d9a441", "#4f9d8f", "#c8553d", "#5b7db1", "#9b6fae", "#8a9a5b"];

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
            color={PART_COLORS[index % PART_COLORS.length]}
            texture={texture}
          />
        ))}
      </group>
    </group>
  );
}

function ExamplePicker({
  selected,
  onSelect,
}: {
  selected: Example;
  onSelect: (example: Example) => void;
}) {
  return (
    <nav className="flex flex-wrap gap-2" aria-label="Examples">
      {EXAMPLES.map((example) => (
        <button
          key={example.name}
          aria-pressed={example === selected}
          className="rounded bg-neutral-700 px-3 py-2 aria-pressed:bg-teal-700"
          onClick={() => onSelect(example)}
        >
          {example.name}
        </button>
      ))}
    </nav>
  );
}

function ExampleChanges({
  changes,
  onApply,
}: {
  changes: ExampleChange[];
  onApply: (change: ExampleChange) => void;
}) {
  return (
    <nav className="flex flex-wrap gap-2" aria-label="Changes">
      {changes.map((change) => (
        <button
          key={change.name}
          className="rounded bg-neutral-700 px-3 py-2"
          onClick={() => onApply(change)}
        >
          {change.name}
        </button>
      ))}
    </nav>
  );
}

function LastUpdates({ updates }: { updates: PartUpdate[] }) {
  const aliases = (list: PartUpdate[]) => list.map((update) => update.alias).join(", ") || "none";
  return (
    <p className="font-mono text-neutral-300">
      Last meshes received: {aliases(updates.filter((update) => !update.isReused))}
      <br />
      Without a new mesh to receive: {aliases(updates.filter((update) => update.isReused))}
    </p>
  );
}

function ModelReport({
  updates,
  report,
}: {
  updates: PartUpdate[];
  report: NonNullable<SceneView["report"]>;
}) {
  return (
    <div className="font-mono text-neutral-300">
      <p>Model: {report.model.size.join(" x ")} m</p>
      <p>Changed: {updates.map(({ alias, size }) => `${alias} ${size.join(" x ")}`).join(", ")}</p>
      {report.followers.length > 0 && (
        <p>
          To review:{" "}
          {report.followers
            .map(({ alias, follows, size }) => `${alias} (follows ${follows}) ${size.join(" x ")}`)
            .join(", ")}
        </p>
      )}
      {report.warnings.map((warning) => (
        <p key={warning.type + warning.part_ids.join()} role="status" className="text-amber-400">
          {warning.type}: {warning.message}
        </p>
      ))}
      {report.warnings_left_out > 0 && <p>And {report.warnings_left_out} more warnings</p>}
    </div>
  );
}

/** Shows the example recipes, built by the Rust engine. */
export function ExampleViewer() {
  const [example, setExample] = useState(EXAMPLES[0]);
  const [testGrid] = useState(createTestGrid);
  const [isGridShown, setIsGridShown] = useState(true);
  const { parts, updates, report, error, isBusy, openParts, setParts, transformPart, cancel } =
    useScene();

  useEffect(() => {
    // React runs effects twice in development, and the engine must get only one request.
    const timer = setTimeout(() => openParts(example.request));
    return () => clearTimeout(timer);
  }, [example, openParts]);

  return (
    <>
      <Canvas camera={{ position: [0, 1.5, 2.5] }}>
        <ambientLight intensity={0.6} />
        <directionalLight position={[3, 5, 4]} intensity={2} />
        <SpinningModel parts={parts} texture={isGridShown ? testGrid : null} />
      </Canvas>
      <section className="absolute left-4 right-4 top-4 flex flex-col gap-3 text-sm text-white">
        <ExamplePicker selected={example} onSelect={setExample} />
        <pre className="max-h-24 overflow-y-auto whitespace-pre-wrap font-mono text-neutral-300">
          {example.recipe}
        </pre>
        {example.changes.length > 0 && (
          <ExampleChanges
            changes={example.changes}
            onApply={(change) =>
              change.isTransform ? transformPart(change.request) : setParts(change.request)
            }
          />
        )}
        <button
          aria-pressed={isGridShown}
          className="self-start rounded bg-neutral-700 px-3 py-2 aria-pressed:bg-teal-700"
          onClick={() => setIsGridShown(!isGridShown)}
        >
          Test grid (10 cm cells)
        </button>
        {isBusy && (
          <button className="self-start rounded bg-neutral-700 px-3 py-2" onClick={cancel}>
            Cancel
          </button>
        )}
        <LastUpdates updates={updates} />
        {report && <ModelReport updates={updates} report={report} />}
        {error && (
          <p role="alert" className="font-mono text-red-400">
            {error}
          </p>
        )}
      </section>
    </>
  );
}
