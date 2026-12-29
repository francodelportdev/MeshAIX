import { useCallback, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { loadParts, mergeParts, type PartSummary, type ScenePart } from "./scene";

type Command = "open_parts" | "set_parts";
type Outcome = { Ok: { parts: PartSummary[] } } | { Err: string };

export interface SceneView {
  parts: ScenePart[];
  /** The aliases of the parts that the last request sent. */
  updated: string[];
  error: string | null;
  isBusy: boolean;
  /** Cancels everything and replaces the model with the parts of a request. */
  openParts: (request: string) => void;
  /** Queues a change of some parts of the model. */
  setParts: (request: string) => void;
  /** Stops the current request and empties the queue. */
  cancel: () => void;
}

function fetchMesh(partId: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("part_mesh", { partId });
}

function sendRequest(command: Command, request: string): Promise<Outcome> {
  return new Promise((resolve) => {
    const outcome = new Channel<Outcome>(resolve);
    invoke(command, { request, outcome }).catch((cause: unknown) =>
      resolve({ Err: String(cause) }),
    );
  });
}

/** Keeps the parts on screen the same as the ones in the engine. */
export function useScene(): SceneView {
  const [parts, setPartList] = useState<ScenePart[]>([]);
  const [updated, setUpdated] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(0);
  const model = useRef(0);
  const lastShown = useRef(Promise.resolve());

  const send = useCallback((command: Command, request: string) => {
    if (command === "open_parts") model.current += 1;
    const ownModel = model.current;
    const isStale = () => ownModel !== model.current;

    const show = async (answer: Promise<Outcome>) => {
      const outcome = await answer;
      if (isStale()) return;
      if ("Err" in outcome) {
        setError(outcome.Err);
        return;
      }
      const loaded = await loadParts(outcome.Ok.parts, fetchMesh);
      if (isStale()) return;
      setPartList((current) => mergeParts(command === "open_parts" ? [] : current, loaded));
      setUpdated(loaded.map((part) => part.alias));
    };

    setError(null);
    setPending((count) => count + 1);
    const answer = sendRequest(command, request);
    // Shown one by one, or an older mesh of the same part could arrive last.
    lastShown.current = lastShown.current
      .then(() => show(answer))
      .catch((cause: unknown) => {
        if (!isStale()) setError(String(cause));
      })
      .finally(() => setPending((count) => count - 1));
  }, []);

  const openParts = useCallback((request: string) => send("open_parts", request), [send]);
  const setParts = useCallback((request: string) => send("set_parts", request), [send]);
  const cancel = useCallback(() => {
    invoke("cancel_parts").catch((cause: unknown) => setError(String(cause)));
  }, []);
  return { parts, updated, error, isBusy: pending > 0, openParts, setParts, cancel };
}
