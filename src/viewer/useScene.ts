import { useCallback, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import type { PartNames } from "../examples/examples";
import {
  loadUpdates,
  mergeParts,
  type ChangedParts,
  type PartUpdate,
  type ScenePart,
} from "./scene";

type Command = "open_parts" | "set_parts" | "transform_part";
/** What a command takes. Only opening a model takes the names of its parts. */
type Payload = { request: string; names?: PartNames };
type Outcome = { Ok: ChangedParts } | { Err: string };

export interface SceneView {
  parts: ScenePart[];
  /** How many models were opened, not counting the ones that kept the view. */
  openedModels: number;
  selectedId: string | null;
  /** Selects a part, or none with null. */
  selectPart: (partId: string | null) => void;
  /** What the last request changed. */
  updates: PartUpdate[];
  /** The rest of the last response: the size of the model and its warnings. */
  report: Omit<ChangedParts, "parts"> | null;
  error: string | null;
  isBusy: boolean;
  /**
   * Cancels everything and replaces the model. Tells whether it is on screen.
   *
   * `keepsView` is for the same model with other names: the camera and the selection stay.
   */
  openParts: (request: string, names: PartNames, keepsView: boolean) => Promise<boolean>;
  /** Queues a change of some parts of the model. */
  setParts: (request: string) => Promise<boolean>;
  /** Queues a move, turn or scale of a part and the ones that follow it. */
  transformPart: (request: string) => Promise<boolean>;
  /** Stops the current request and empties the queue. */
  cancel: () => void;
}

function fetchMesh(meshId: number): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("part_mesh", { meshId });
}

function sendRequest(command: Command, payload: Payload): Promise<Outcome> {
  return new Promise((resolve) => {
    const outcome = new Channel<Outcome>(resolve);
    invoke(command, { ...payload, outcome }).catch((cause: unknown) =>
      resolve({ Err: String(cause) }),
    );
  });
}

/** Keeps the parts on screen the same as the ones in the engine. */
export function useScene(): SceneView {
  const [parts, setPartList] = useState<ScenePart[]>([]);
  const [openedModels, setOpenedModels] = useState(0);
  const [selectedId, selectPart] = useState<string | null>(null);
  const [updates, setUpdates] = useState<PartUpdate[]>([]);
  const [report, setReport] = useState<SceneView["report"]>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(0);
  const model = useRef(0);
  const shown = useRef<ScenePart[]>([]);
  const lastShown = useRef<Promise<unknown>>(Promise.resolve());

  const send = useCallback((command: Command, payload: Payload, keepsView = true) => {
    if (command === "open_parts") model.current += 1;
    const ownModel = model.current;
    const isStale = () => ownModel !== model.current;

    const show = async (answer: Promise<Outcome>) => {
      const outcome = await answer;
      if (isStale()) return false;
      if ("Err" in outcome) {
        setError(outcome.Err);
        return false;
      }
      const current = command === "open_parts" ? [] : shown.current;
      const loaded = await loadUpdates(outcome.Ok.parts, current, fetchMesh);
      if (isStale()) return false;
      const before = shown.current;
      const previous = new Set(before.map((part) => part.geometry));
      shown.current = mergeParts(current, loaded);
      shown.current.forEach((part) => previous.delete(part.geometry));
      // Copies share a geometry, so it is freed only when no part has it.
      previous.forEach((geometry) => geometry.dispose());
      setPartList(shown.current);
      if (!keepsView) setOpenedModels((count) => count + 1);
      if (command === "open_parts") {
        const after = keepsView ? shown.current : [];
        selectPart((id) => after[before.findIndex((part) => part.id === id)]?.id ?? null);
      }
      setUpdates(loaded);
      setReport(outcome.Ok);
      return true;
    };

    setError(null);
    setPending((count) => count + 1);
    const answer = sendRequest(command, payload);
    // Shown one by one, or an older mesh of the same part could arrive last.
    const isShown = lastShown.current
      .then(() => show(answer))
      .catch((cause: unknown) => {
        if (!isStale()) setError(String(cause));
        return false;
      })
      .finally(() => setPending((count) => count - 1));
    lastShown.current = isShown;
    return isShown;
  }, []);

  const openParts = useCallback(
    (request: string, names: PartNames, keepsView: boolean) =>
      send("open_parts", { request, names }, keepsView),
    [send],
  );
  const setParts = useCallback((request: string) => send("set_parts", { request }), [send]);
  const transformPart = useCallback(
    (request: string) => send("transform_part", { request }),
    [send],
  );
  const cancel = useCallback(() => {
    invoke("cancel_parts").catch((cause: unknown) => setError(String(cause)));
  }, []);
  const isBusy = pending > 0;
  return {
    parts,
    openedModels,
    selectedId,
    selectPart,
    updates,
    report,
    error,
    isBusy,
    openParts,
    setParts,
    transformPart,
    cancel,
  };
}
