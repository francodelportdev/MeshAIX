import { invoke } from "@tauri-apps/api/core";
import { useEffect } from "react";
import { Editor } from "./layout/Editor";
import "./App.css";

function App() {
  useEffect(() => {
    invoke("show_window").catch(console.error);
  }, []);

  return <Editor />;
}

export default App;
