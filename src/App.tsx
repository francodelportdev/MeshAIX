import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Canvas, type RootState } from "@react-three/fiber";
import { BenchmarkScene } from "./benchmark/BenchmarkScene";
import { LEVELS } from "./benchmark/levels";
import { runBenchmark, type LevelResult } from "./benchmark/runBenchmark";
import "./App.css";

const MAX_PIXEL_RATIO = Number(import.meta.env.VITE_MAX_PIXEL_RATIO ?? Infinity);
// Window managers may maximize the window, so the canvas size must not depend on it.
const CANVAS_SIZE = import.meta.env.VITE_FILL_WINDOW ? "h-full w-full" : "h-[800px] w-[1280px]";

async function printResult(result: LevelResult): Promise<void> {
  const report = JSON.stringify(result);
  if (isTauri()) {
    await invoke("print_benchmark_result", { report });
    return;
  }
  console.info(report);
}

function App() {
  const [renderState, setRenderState] = useState<RootState | null>(null);
  const [level, setLevel] = useState(LEVELS[0]);
  const [results, setResults] = useState<LevelResult[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!renderState) return;
    const controller = new AbortController();
    const showError = (cause: unknown) => {
      if (!controller.signal.aborted) setError(String(cause));
    };
    runBenchmark(renderState, controller.signal, setLevel, (result) => {
      setResults((previous) => [...previous, result]);
      printResult(result).catch(showError);
    }).catch(showError);
    return () => controller.abort();
  }, [renderState]);

  const isDone = results.length === LEVELS.length;

  return (
    <main className="relative h-screen w-screen overflow-hidden bg-neutral-900">
      <div className={CANVAS_SIZE}>
        <Canvas
          dpr={Math.min(window.devicePixelRatio, MAX_PIXEL_RATIO)}
          camera={{ fov: 50 }}
          onCreated={setRenderState}
        >
          <BenchmarkScene level={level} />
        </Canvas>
      </div>
      <section className="absolute left-4 top-4 rounded bg-black/70 p-3 font-mono text-sm text-white">
        <p>{isDone ? "Done" : `Measuring ${level.triangles.toLocaleString("en")} triangles`}</p>
        {results.map((result) => (
          <p key={result.triangles}>
            {result.triangles.toLocaleString("en")}: {result.averageFps.toFixed(1)} FPS, p95{" "}
            {result.p95FrameMs.toFixed(1)} ms, slow {result.slowFramePercent.toFixed(1)}%, synced{" "}
            {result.syncedFrameMs.toFixed(1)} ms
          </p>
        ))}
        {error && <p className="text-red-400">{error}</p>}
      </section>
    </main>
  );
}

export default App;
