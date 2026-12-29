import { useEffect, useRef, useState } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import type { BufferGeometry, Group } from "three";
import { EXAMPLES, type Example, type ExampleChange } from "./examples";
import type { ScenePart } from "./scene";
import { useScene } from "./useScene";

const Z_UP_TO_Y_UP: [number, number, number] = [-Math.PI / 2, 0, 0];

// Tells the parts apart until they have materials.
const PART_COLORS = ["#d9a441", "#4f9d8f", "#c8553d", "#5b7db1", "#9b6fae", "#8a9a5b"];

function PartMesh({ geometry, color }: { geometry: BufferGeometry; color: string }) {
  useEffect(() => () => geometry.dispose(), [geometry]);
  return (
    <mesh geometry={geometry}>
      <meshStandardMaterial color={color} />
    </mesh>
  );
}

function SpinningModel({ parts }: { parts: ScenePart[] }) {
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
            color={PART_COLORS[index % PART_COLORS.length]}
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
  isDisabled,
  onApply,
}: {
  changes: ExampleChange[];
  isDisabled: boolean;
  onApply: (request: string) => void;
}) {
  return (
    <nav className="flex flex-wrap gap-2" aria-label="Changes">
      {changes.map((change) => (
        <button
          key={change.name}
          disabled={isDisabled}
          className="rounded bg-neutral-700 px-3 py-2 disabled:opacity-50"
          onClick={() => onApply(change.request)}
        >
          {change.name}
        </button>
      ))}
    </nav>
  );
}

/** Shows the example recipes, built by the Rust engine. */
export function ExampleViewer() {
  const [example, setExample] = useState(EXAMPLES[0]);
  const { parts, updated, error, isBusy, openParts, setParts } = useScene();

  useEffect(() => {
    // React runs effects twice in development, and the engine must get only one request.
    const timer = setTimeout(() => void openParts(example.request));
    return () => clearTimeout(timer);
  }, [example, openParts]);

  return (
    <>
      <Canvas camera={{ position: [0, 1.5, 2.5] }}>
        <ambientLight intensity={0.6} />
        <directionalLight position={[3, 5, 4]} intensity={2} />
        <SpinningModel parts={parts} />
      </Canvas>
      <section className="absolute left-4 right-4 top-4 flex flex-col gap-3 text-sm text-white">
        <ExamplePicker selected={example} onSelect={setExample} />
        <pre className="max-h-24 overflow-y-auto whitespace-pre-wrap font-mono text-neutral-300">
          {example.recipe}
        </pre>
        {example.changes.length > 0 && (
          <ExampleChanges
            changes={example.changes}
            isDisabled={isBusy}
            onApply={(request) => void setParts(request)}
          />
        )}
        <p className="font-mono text-neutral-300">Last meshes received: {updated.join(", ")}</p>
        {error && (
          <p role="alert" className="font-mono text-red-400">
            {error}
          </p>
        )}
      </section>
    </>
  );
}
