import { useState } from "react";
import { Benchmark } from "./benchmark/Benchmark";
import { MeshLoadBenchmark } from "./benchmark/MeshLoadBenchmark";
import { ExampleViewer } from "./viewer/ExampleViewer";
import "./App.css";

const BUTTON_CLASS = "rounded bg-neutral-700 px-3 py-2 text-white";

function App() {
  const [benchmark, setBenchmark] = useState<unknown>(import.meta.env.VITE_BENCHMARK);

  if (benchmark === "fps") return <Benchmark />;
  if (benchmark === "load") return <MeshLoadBenchmark />;
  return (
    <main className="relative h-screen w-screen overflow-hidden bg-neutral-900">
      <ExampleViewer />
      <div className="absolute bottom-4 left-4 flex gap-2">
        <button className={BUTTON_CLASS} onClick={() => setBenchmark("fps")}>
          Run benchmark
        </button>
        <button className={BUTTON_CLASS} onClick={() => setBenchmark("load")}>
          Run mesh load test
        </button>
      </div>
    </main>
  );
}

export default App;
