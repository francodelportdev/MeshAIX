import { useState } from "react";
import { Benchmark } from "./benchmark/Benchmark";
import { MeshLoadBenchmark } from "./benchmark/MeshLoadBenchmark";
import { Header } from "./header/Header";
import { ExampleViewer } from "./viewer/ExampleViewer";
import "./App.css";

const BUTTON_CLASS = "rounded-lg bg-raised px-3 py-2";

function App() {
  const [benchmark, setBenchmark] = useState<unknown>(import.meta.env.VITE_BENCHMARK);

  if (benchmark === "fps") return <Benchmark />;
  if (benchmark === "load") return <MeshLoadBenchmark />;
  return (
    <div className="flex h-screen flex-col">
      <Header />
      <main className="relative min-h-0 flex-1 overflow-hidden bg-viewport">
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
    </div>
  );
}

export default App;
