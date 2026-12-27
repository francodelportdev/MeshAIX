import { useState } from "react";
import { Benchmark } from "./benchmark/Benchmark";
import { CubeViewer } from "./viewer/CubeViewer";
import "./App.css";

function App() {
  const [isBenchmarking, setIsBenchmarking] = useState(false);

  if (isBenchmarking) return <Benchmark />;
  return (
    <main className="relative h-screen w-screen overflow-hidden bg-neutral-900">
      <CubeViewer />
      <button
        className="absolute bottom-4 left-4 rounded bg-neutral-700 px-3 py-2 text-white"
        onClick={() => setIsBenchmarking(true)}
      >
        Run benchmark
      </button>
    </main>
  );
}

export default App;
