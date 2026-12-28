import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Canvas, useFrame } from "@react-three/fiber";
import { BufferAttribute, BufferGeometry, type Group } from "three";
import { decodeMaix, type MeshData } from "./maix";

const Z_UP_TO_Y_UP: [number, number, number] = [-Math.PI / 2, 0, 0];

function createGeometry(mesh: MeshData): BufferGeometry {
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new BufferAttribute(mesh.positions, 3));
  geometry.setAttribute("normal", new BufferAttribute(mesh.normals, 3));
  geometry.setAttribute("uv", new BufferAttribute(mesh.uvs, 2));
  geometry.setIndex(new BufferAttribute(mesh.indices, 1));
  return geometry;
}

async function loadCube(): Promise<BufferGeometry> {
  return createGeometry(decodeMaix(await invoke<ArrayBuffer>("cut_cube_mesh")));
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

/** Shows the cube cut by the Rust engine. */
export function CubeViewer() {
  const [geometry, setGeometry] = useState<BufferGeometry | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    loadCube().then(setGeometry, (cause: unknown) => setError(String(cause)));
  }, []);

  return (
    <>
      <Canvas camera={{ position: [0, 1.5, 2.5] }}>
        <ambientLight intensity={0.6} />
        <directionalLight position={[3, 5, 4]} intensity={2} />
        {geometry && <SpinningMesh geometry={geometry} />}
      </Canvas>
      {error && <p className="absolute left-4 top-4 text-red-400">{error}</p>}
    </>
  );
}
