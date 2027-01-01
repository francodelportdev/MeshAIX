import { useCallback, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import type { MaterialRequest, PartNames } from "../examples/examples";
import {
  loadUpdates,
  mergeParts,
  type ChangedParts,
  type PartPose,
  type PartUpdate,
  type ScenePart,
} from "./scene";

/** The changes of the model that the engine knows. */
export type Edit =
  | "set_parts"
  | "transform_part"
  | "set_material"
  | "rename_part"
  | "set_visibility"
  | "delete_part"
  | "place_on_floor"
  | "reset_part";

/** Why the engine rejected a request. */
export type ErrorCode =
  | "invalid_request"
  | "invalid_name"
  | "invalid_shape"
  | "unknown_part"
  | "too_large"
  | "invalid_project"
  | "cancelled"
  | "engine_stopped";

/** Why a project file could not be opened or saved. */
export type FileErrorCode =
  | "not_a_project"
  | "newer_version"
  | "damaged_file"
  | "invalid_project"
  | "too_large_file"
  | "missing_file"
  | "changed_file"
  | "missing_folder"
  | "no_permission"
  | "disk_full"
  | "not_read"
  | "not_written";

export interface SceneError {
  /** `not_opened` is for a failure while opening a model that does not come from a file. */
  code: ErrorCode | FileErrorCode | "not_opened";
  /** The technical message, in English. */
  detail: string;
}

type Command = "open_parts" | "open_project" | "edit_scene" | "undo" | "redo";
type Payload = Record<string, unknown>;
type Answer = ChangedParts & { can_undo: boolean; can_redo: boolean };
type Failure = { code: ErrorCode | FileErrorCode | "model_changed"; detail: string };
type Outcome = { Ok: Answer } | { Err: Failure };

/**
 * How a request ended. `outdated` is for a model that was not opened, because the one on screen
 * got another request after asking what would be lost.
 */
export type Ending = "shown" | "failed" | "cancelled" | "outdated";

/** A model to open. */
export interface Model {
  /** The parts to create, as `set_parts` takes them. */
  content: object;
  materials: MaterialRequest[];
  names: PartNames;
  /** What to call the project. */
  projectName: string;
}

/** Where a project comes from. `picked` is the file that the user just chose in the dialog. */
export type Origin = { from: "new" | "picked" | "draft" } | { from: "recent"; path: string };

/** How much of a project is built, as Rust sends it. */
interface Progress {
  built: number;
  total: number;
}

/** A model that is not on screen yet. */
export interface Opening {
  /** From 0 to 1. Null until it is known. */
  share: number | null;
  /** False once the engine has the new model, and only its meshes are missing. */
  canCancel: boolean;
}

/** The steps that the user can go back and forth. */
export interface EditHistory {
  canUndo: boolean;
  canRedo: boolean;
  undo: () => void;
  redo: () => void;
}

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
  error: SceneError | null;
  isBusy: boolean;
  /** Null while nothing is opening. */
  opening: Opening | null;
  history: EditHistory;
  /** Tells whether the open model was changed, or is about to be. */
  isEdited: boolean;
  /**
   * Cancels everything and replaces the model, unless it got another request after `since`.
   *
   * `keepsView` is for the same model with other names: the camera and the selection stay.
   */
  openModel: (model: Model, keepsView: boolean, since: number) => Promise<Ending>;
  /** Cancels everything and opens another project, unless this one got a request after `since`. */
  openProject: (origin: Origin, since: number) => Promise<Ending>;
  /** Queues a change of the model. Tells whether it is on screen. */
  edit: (edit: Edit, request: object) => Promise<boolean>;
  /** Asks where `transform_part` would leave the parts, without changing them. Null if it fails. */
  previewTransform: (request: object) => Promise<PartPose[] | null>;
  /** Waits until every request sent so far is done, whether it worked or not. */
  settle: () => Promise<void>;
  /** Stops the model that is opening. The one on screen stays. */
  cancelOpening: () => void;
}

const NO_STEPS = { canUndo: false, canRedo: false };

function fetchMesh(meshId: number): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("part_mesh", { meshId });
}

/** The code to explain why a model did not open. A file explains it better than the engine. */
function openingCode(command: Command, code: SceneError["code"]): SceneError["code"] {
  if (command === "open_parts") return "not_opened";
  return code === "too_large" ? "too_large_file" : code;
}

/** Describes a failure of a command, or of the connection with the engine. */
export function readFailure(cause: unknown): SceneError {
  const isFailure = typeof cause === "object" && cause !== null && "code" in cause;
  return isFailure ? (cause as SceneError) : engineFailure(cause);
}

function engineFailure(cause: unknown): SceneError & { code: ErrorCode } {
  return { code: "engine_stopped", detail: String(cause) };
}

function sendRequest(command: Command, payload: Payload): Promise<Outcome> {
  return new Promise((resolve) => {
    const outcome = new Channel<Outcome>(resolve);
    invoke(command, { ...payload, outcome }).catch((cause: unknown) =>
      resolve({ Err: engineFailure(cause) }),
    );
  });
}

/** The part to select after an edit: the next one if the selected one was deleted, or the last. */
function selectionAfter(id: string | null, before: ScenePart[], order: string[]): string | null {
  if (id === null || order.includes(id)) return id;
  const rest = before.slice(before.findIndex((part) => part.id === id) + 1);
  return rest.find((part) => order.includes(part.id))?.id ?? order.at(-1) ?? null;
}

/** Keeps the parts on screen the same as the ones in the engine. */
export function useScene(): SceneView {
  const [parts, setPartList] = useState<ScenePart[]>([]);
  const [openedModels, setOpenedModels] = useState(0);
  const [selectedId, selectPart] = useState<string | null>(null);
  const [updates, setUpdates] = useState<PartUpdate[]>([]);
  const [report, setReport] = useState<SceneView["report"]>(null);
  const [error, setError] = useState<SceneError | null>(null);
  const [steps, setSteps] = useState(NO_STEPS);
  const [opening, setOpening] = useState<Opening | null>(null);
  const [pending, setPending] = useState(0);
  const [pendingEdits, setPendingEdits] = useState(0);
  const model = useRef(0);
  const shown = useRef<ScenePart[]>([]);
  const lastShown = useRef<Promise<unknown>>(Promise.resolve());

  const send = useCallback((command: Command, payload: Payload, keepsView = true) => {
    const isOpening = command === "open_parts" || command === "open_project";
    let ownModel = model.current;
    const isStale = () => ownModel !== model.current;
    const fail = ({ code, detail }: SceneError) => {
      // The user asked for it, so there is nothing to explain.
      if (isStale() || code === "cancelled") return;
      setError({ code: isOpening ? openingCode(command, code) : code, detail });
    };

    const show = async (answer: Promise<Outcome>): Promise<Ending> => {
      const outcome = await answer;
      if (isStale()) return "cancelled";
      if ("Err" in outcome) {
        const { code, detail } = outcome.Err;
        if (code === "model_changed") return "outdated";
        fail({ code, detail });
        return code === "cancelled" ? "cancelled" : "failed";
      }
      const { parts: changed, order, can_undo, can_redo } = outcome.Ok;
      const current = isOpening ? [] : shown.current;
      const loaded = await loadUpdates(changed, current, fetchMesh);
      if (isStale()) return "cancelled";
      const before = shown.current;
      const previous = new Set(before.map((part) => part.geometry));
      shown.current = mergeParts(current, loaded, order);
      shown.current.forEach((part) => previous.delete(part.geometry));
      // Copies share a geometry, so it is freed only when no part has it.
      previous.forEach((geometry) => geometry.dispose());
      setPartList(shown.current);
      setSteps({ canUndo: can_undo, canRedo: can_redo });
      if (!keepsView) setOpenedModels((count) => count + 1);
      selectPart((id) => {
        if (!isOpening) return selectionAfter(id, before, order);
        const after = keepsView ? shown.current : [];
        return after[before.findIndex((part) => part.id === id)]?.id ?? null;
      });
      setUpdates(loaded);
      setReport(outcome.Ok);
      return "shown";
    };

    const isEdit = command === "edit_scene";
    setError(null);
    if (isOpening) setOpening({ share: null, canCancel: true });
    setPending((count) => count + 1);
    if (isEdit) setPendingEdits((count) => count + 1);
    const answer = sendRequest(command, payload).then((outcome) => {
      // Until it opens, the answers about the model before it still have to show.
      if (isOpening && "Ok" in outcome) {
        ownModel = model.current += 1;
        setOpening({ share: 1, canCancel: false });
      }
      return outcome;
    });
    // Shown one by one, or an older mesh of the same part could arrive last.
    const isShown = lastShown.current
      .then(() => show(answer))
      .catch((cause: unknown): Ending => {
        fail(engineFailure(cause));
        return "failed";
      })
      .finally(() => {
        setPending((count) => count - 1);
        if (isEdit) setPendingEdits((count) => count - 1);
        if (isOpening) setOpening(null);
      });
    lastShown.current = isShown;
    return isShown;
  }, []);

  const openModel = useCallback(
    ({ content, materials, names, projectName }: Model, keepsView: boolean, since: number) =>
      send(
        "open_parts",
        {
          model: { name: projectName, request: JSON.stringify(content), materials, names },
          since,
        },
        keepsView,
      ),
    [send],
  );
  const openProject = useCallback(
    (origin: Origin, since: number) => {
      const progress = new Channel<Progress>(({ built, total }) => {
        const share = total > 0 ? built / total : 1;
        // Only while it can be cancelled, because this could arrive after the answer.
        setOpening((current) => (current?.canCancel ? { ...current, share } : current));
      });
      return send("open_project", { origin, since, progress }, false);
    },
    [send],
  );
  const edit = useCallback(
    async (kind: Edit, request: object) =>
      (await send("edit_scene", { edit: kind, request: JSON.stringify(request) })) === "shown",
    [send],
  );
  const previewTransform = useCallback(async (request: object) => {
    try {
      return await invoke<PartPose[]>("preview_transform", { request: JSON.stringify(request) });
    } catch (cause) {
      setError(readFailure(cause));
      return null;
    }
  }, []);
  const undo = useCallback(() => void send("undo", {}), [send]);
  const redo = useCallback(() => void send("redo", {}), [send]);
  const history = useMemo(() => ({ ...steps, undo, redo }), [steps, undo, redo]);
  const settle = useCallback(async () => {
    await lastShown.current;
  }, []);
  const cancelOpening = useCallback(() => {
    invoke("cancel_opening").catch((cause: unknown) => setError(engineFailure(cause)));
  }, []);
  return {
    parts,
    openedModels,
    selectedId,
    selectPart,
    updates,
    report,
    error,
    isBusy: pending > 0,
    opening,
    history,
    isEdited: steps.canUndo || steps.canRedo || pendingEdits > 0,
    openModel,
    openProject,
    edit,
    previewTransform,
    settle,
    cancelOpening,
  };
}
