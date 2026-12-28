import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Canvas } from "@react-three/fiber";
import type { BufferGeometry, WebGLRenderer } from "three";
import { decodeMaix } from "../viewer/maix";
import { createMeshGeometry } from "../viewer/meshGeometry";
import { median } from "./frameStats";
import { printResult } from "./printResult";

const RUNS = 12;
const PAUSE_MS = 500;

interface LoadTimes {
  bytes: number;
  triangles: number;
  receivedMs: number;
  decodedMs: number;
  firstFrameMs: number;
}

interface LoadSummary {
  bytes: number;
  triangles: number;
  coldFirstFrameMs: number;
  medianFirstFrameMs: number;
  worstFirstFrameMs: number;
  runs: LoadTimes[];
}

function summarize(runs: LoadTimes[]): LoadSummary {
  const [cold, ...warm] = runs;
  const warmFrames = warm.map((run) => run.firstFrameMs);
  return {
    bytes: cold.bytes,
    triangles: cold.triangles,
    coldFirstFrameMs: cold.firstFrameMs,
    medianFirstFrameMs: median(warmFrames),
    worstFirstFrameMs: Math.max(...warmFrames),
    runs,
  };
}

function waitForGpu(gl: WebGLRenderer): void {
  const context = gl.getContext();
  context.readPixels(0, 0, 1, 1, context.RGBA, context.UNSIGNED_BYTE, new Uint8Array(4));
}

/** Measures the time from asking Rust for a large mesh until its first frame is ready. */
export function MeshLoadBenchmark() {
  const [isReady, setIsReady] = useState(false);
  const [geometry, setGeometry] = useState<BufferGeometry | null>(null);
  const [summary, setSummary] = useState<LoadSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const onDrawn = useRef<((gl: WebGLRenderer) => void) | null>(null);

  useEffect(() => {
    if (!isReady) return;
    let isCancelled = false;

    async function measureLoad(): Promise<LoadTimes> {
      const start = performance.now();
      const buffer = await invoke<ArrayBuffer>("benchmark_mesh");
      const receivedMs = performance.now() - start;
      const mesh = decodeMaix(buffer);
      const decodedMs = performance.now() - start;
      const firstFrame = new Promise<number>((resolve) => {
        onDrawn.current = (gl) => {
          onDrawn.current = null;
          waitForGpu(gl);
          requestAnimationFrame(() => resolve(performance.now() - start));
        };
      });
      setGeometry(createMeshGeometry(mesh));
      return {
        bytes: buffer.byteLength,
        triangles: mesh.indices.length / 3,
        receivedMs,
        decodedMs,
        firstFrameMs: await firstFrame,
      };
    }

    async function runAll(): Promise<void> {
      const runs: LoadTimes[] = [];
      while (runs.length < RUNS) {
        await new Promise((resolve) => setTimeout(resolve, PAUSE_MS));
        if (isCancelled) return;
        runs.push(await measureLoad());
        setGeometry(null);
      }
      const result = summarize(runs);
      setSummary(result);
      await printResult(result);
    }

    runAll().catch((cause: unknown) => setError(String(cause)));
    return () => {
      isCancelled = true;
    };
  }, [isReady]);

  return (
    <main className="relative h-screen w-screen overflow-hidden bg-neutral-900">
      <div className="h-[800px] w-[1280px]">
        <Canvas camera={{ position: [0, 1.5, 2.5] }} onCreated={() => setIsReady(true)}>
          <ambientLight intensity={0.6} />
          <directionalLight position={[3, 5, 4]} intensity={2} />
          {geometry && (
            <mesh geometry={geometry} onAfterRender={(gl) => onDrawn.current?.(gl)}>
              <meshStandardMaterial color="#d9a441" />
            </mesh>
          )}
        </Canvas>
      </div>
      <section className="absolute left-4 top-4 rounded bg-black/70 p-3 font-mono text-sm text-white">
        {!summary && !error && <p>Measuring mesh load</p>}
        {summary && (
          <p>
            Done. {summary.triangles.toLocaleString("en")} triangles,{" "}
            {(summary.bytes / 1e6).toFixed(1)} MB. First frame: cold{" "}
            {summary.coldFirstFrameMs.toFixed(0)} ms, median {summary.medianFirstFrameMs.toFixed(0)}{" "}
            ms, worst {summary.worstFirstFrameMs.toFixed(0)} ms
          </p>
        )}
        {error && <p className="text-red-400">{error}</p>}
      </section>
    </main>
  );
}
