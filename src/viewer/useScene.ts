import { useCallback, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { loadParts, mergeParts, type PartSummary, type ScenePart } from "./scene";

export interface SceneView {
  parts: ScenePart[];
  /** The aliases of the parts that the last request sent. */
  updated: string[];
  error: string | null;
  isBusy: boolean;
  /** Replaces the model with the parts of a request. */
  openParts: (request: string) => Promise<void>;
  /** Changes some parts of the model. */
  setParts: (request: string) => Promise<void>;
}

function fetchMesh(partId: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("part_mesh", { partId });
}

/** Keeps the parts on screen the same as the ones in the engine. */
export function useScene(): SceneView {
  const [parts, setPartList] = useState<ScenePart[]>([]);
  const [updated, setUpdated] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const latest = useRef(0);

  const send = useCallback(async (command: "open_parts" | "set_parts", request: string) => {
    const number = ++latest.current;
    const isStale = () => number !== latest.current;
    setIsBusy(true);
    try {
      const response = await invoke<{ parts: PartSummary[] }>(command, { request });
      const loaded = await loadParts(response.parts, fetchMesh);
      if (isStale()) return;
      setPartList((current) => mergeParts(command === "open_parts" ? [] : current, loaded));
      setUpdated(loaded.map((part) => part.alias));
      setError(null);
    } catch (cause) {
      if (!isStale()) setError(String(cause));
    } finally {
      if (!isStale()) setIsBusy(false);
    }
  }, []);

  const openParts = useCallback((request: string) => send("open_parts", request), [send]);
  const setParts = useCallback((request: string) => send("set_parts", request), [send]);
  return { parts, updated, error, isBusy, openParts, setParts };
}
