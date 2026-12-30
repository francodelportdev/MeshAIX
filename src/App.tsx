import { Benchmark } from "./benchmark/Benchmark";
import { MeshLoadBenchmark } from "./benchmark/MeshLoadBenchmark";
import { Editor } from "./layout/Editor";
import "./App.css";

const BENCHMARK: unknown = import.meta.env.VITE_BENCHMARK;

function App() {
  if (BENCHMARK === "fps") return <Benchmark />;
  if (BENCHMARK === "load") return <MeshLoadBenchmark />;
  return <Editor />;
}

export default App;
