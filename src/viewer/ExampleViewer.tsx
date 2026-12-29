import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Canvas, useFrame } from "@react-three/fiber";
import type { BufferGeometry, Group } from "three";
import { EXAMPLES, type Example } from "./examples";
import { decodeMaix } from "./maix";
import { createMeshGeometry } from "./meshGeometry";

const Z_UP_TO_Y_UP: [number, number, number] = [-Math.PI / 2, 0, 0];

async function loadShape(recipe: string): Promise<BufferGeometry> {
  return createMeshGeometry(decodeMaix(await invoke<ArrayBuffer>("shape_mesh", { recipe })));
}

function SpinningMesh({ geometry }: { geometry: BufferGeometry }) {
  const group = useRef<Group>(null);
  useFrame((_, delta) => {
    if (group.current) group.current.rotation.z += delta * 0.6;
  });
  return (
    <group rotation={Z_UP_TO_Y_UP}>
      <group ref={group}>
        <mesh geometry={geometry}>
          <meshStandardMaterial color="#d9a441" />
        </mesh>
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

/** Shows the example recipes, built by the Rust engine. */
export function ExampleViewer() {
  const [example, setExample] = useState(EXAMPLES[0]);
  const [geometry, setGeometry] = useState<BufferGeometry | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let isStale = false;
    loadShape(example.recipe).then(
      (loaded) => {
        if (isStale) return;
        setGeometry(loaded);
        setError(null);
      },
      (cause: unknown) => {
        if (!isStale) setError(String(cause));
      },
    );
    return () => {
      isStale = true;
    };
  }, [example]);

  useEffect(() => () => geometry?.dispose(), [geometry]);

  return (
    <>
      <Canvas camera={{ position: [0, 1.5, 2.5] }}>
        <ambientLight intensity={0.6} />
        <directionalLight position={[3, 5, 4]} intensity={2} />
        {geometry && <SpinningMesh geometry={geometry} />}
      </Canvas>
      <section className="absolute left-4 right-4 top-4 flex flex-col gap-3 text-sm text-white">
        <ExamplePicker selected={example} onSelect={setExample} />
        <pre className="max-h-24 overflow-y-auto whitespace-pre-wrap font-mono text-neutral-300">
          {example.recipe}
        </pre>
        {error && (
          <p role="alert" className="font-mono text-red-400">
            {error}
          </p>
        )}
      </section>
    </>
  );
}
