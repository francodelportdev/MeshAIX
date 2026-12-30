import { invoke } from "@tauri-apps/api/core";
import { useEffect } from "react";
import { Benchmark } from "./benchmark/Benchmark";
import { MeshLoadBenchmark } from "./benchmark/MeshLoadBenchmark";
import { Editor } from "./layout/Editor";
import "./App.css";

const BENCHMARK: unknown = import.meta.env.VITE_BENCHMARK;

function App() {
  useEffect(() => {
    invoke("show_window").catch(console.error);
  }, []);

  if (BENCHMARK === "fps") return <Benchmark />;
  if (BENCHMARK === "load") return <MeshLoadBenchmark />;
  return <Editor />;
}

export default App;
