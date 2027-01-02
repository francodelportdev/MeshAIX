import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import type { MaterialRequest, PartNames } from "../examples/examples";
import { ModelFeed, type ModelUpdate } from "./modelFeed";
import { loadUpdates, mergeParts, type PartPose, type ScenePart } from "./scene";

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
  | "agent_working"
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
type Failure = { code: ErrorCode | FileErrorCode | "model_changed"; detail: string };
/** When it works, the version of the model where it is done. */
type Outcome = { Ok: number } | { Err: Failure };

/** A model that was asked for and is not on screen. */
interface PendingModel {
  keepsView: boolean;
  outcome: Promise<Outcome>;
  /** Null until it arrives. */
  answer: Outcome | null;
}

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
  /** Tells whether only the agent can change the model. */
  isAgentWorking: boolean;
  selectedId: string | null;
  /** Selects a part, or none with null. */
  selectPart: (partId: string | null) => void;
  error: SceneError | null;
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
  /** Waits for the engine, and tells whether it has a model, as when the page loads again. */
  hasOpenModel: () => Promise<boolean>;
  /**
   * Queues a change of the model. Tells whether it went well.
   *
   * One that arrives after the agent starts is dropped, and that is not a failure.
   */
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
  if (code === "agent_working") return code;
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

function followModel(receive: (update: ModelUpdate) => void): Promise<void> {
  return invoke("watch_scene", { updates: new Channel<ModelUpdate>(receive) });
}

/** Takes the request that opened a version of the model, and forgets the ones before it. */
async function takeOpened(
  pending: PendingModel[],
  { kind, version }: ModelUpdate,
): Promise<PendingModel | null> {
  // Any other change leaves the model that was open.
  if (kind === "change") return null;
  let count = 0;
  for (const [index, { outcome, answer }] of pending.entries()) {
    // A whole model may arrive while another one is still opening, and must not wait for it.
    const answered = kind === "whole" ? answer : await outcome;
    if (!answered) break;
    if (!("Ok" in answered) || answered.Ok > version) continue;
    count = index + 1;
    if (answered.Ok === version) break;
  }
  return pending.splice(0, count).at(-1) ?? null;
}

/** Keeps the parts on screen the same as the ones in the engine. */
export function useScene(): SceneView {
  const [parts, setPartList] = useState<ScenePart[]>([]);
  const [openedModels, setOpenedModels] = useState(0);
  const [selectedId, selectPart] = useState<string | null>(null);
  const [error, setError] = useState<SceneError | null>(null);
  const [steps, setSteps] = useState(NO_STEPS);
  const [isAgentWorking, setIsAgentWorking] = useState(false);
  const [opening, setOpening] = useState<Opening | null>(null);
  const [pendingEdits, setPendingEdits] = useState(0);
  const [feed] = useState(() => new ModelFeed(followModel));
  const model = useRef(0);
  const shown = useRef<ScenePart[]>([]);
  const shownVersion = useRef<number | null>(null);
  const pendingModels = useRef<PendingModel[]>([]);
  const lastSent = useRef<Promise<unknown>>(Promise.resolve());

  const show = useCallback(async (update: ModelUpdate) => {
    const { parts: changed, order, version } = update;
    const opened = await takeOpened(pendingModels.current, update);
    const isAnother = opened !== null || update.kind === "opened";
    const current = isAnother ? [] : shown.current;
    const loaded = await loadUpdates(changed, current, fetchMesh);
    const before = shown.current;
    const previous = new Set(before.map((part) => part.geometry));
    shown.current = mergeParts(current, loaded, order);
    shown.current.forEach((part) => previous.delete(part.geometry));
    // Copies share a geometry, so it is freed only when no part has it.
    previous.forEach((geometry) => geometry.dispose());
    setPartList(shown.current);
    setSteps({ canUndo: update.can_undo, canRedo: update.can_redo });
    setIsAgentWorking(update.is_agent_working);
    // When the page loads again, the model was already open but the camera never saw it.
    const isFirst = shownVersion.current === null && version > 0;
    const keepsView = opened ? opened.keepsView : !isAnother && !isFirst;
    shownVersion.current = version;
    if (!keepsView) setOpenedModels((count) => count + 1);
    selectPart((id) => {
      if (!isAnother) return selectionAfter(id, before, order);
      const after = keepsView ? shown.current : [];
      return after[before.findIndex((part) => part.id === id)]?.id ?? null;
    });
  }, []);

  useEffect(() => {
    feed.start(show);
    return () => feed.stop();
  }, [feed, show]);

  const send = useCallback(
    (command: Command, payload: Payload, keepsView = true) => {
      const isOpening = command === "open_parts" || command === "open_project";
      const isEdit = command === "edit_scene";
      let ownModel = model.current;
      const fail = ({ code, detail }: SceneError): Ending => {
        // The user asked for it, or for another model, so there is nothing to explain.
        if (ownModel !== model.current || code === "cancelled") return "cancelled";
        // The notice of the agent already explains it.
        if (code === "agent_working" && !isOpening) return "cancelled";
        setError({ code: isOpening ? openingCode(command, code) : code, detail });
        return "failed";
      };

      const show = async (outcome: Outcome): Promise<Ending> => {
        if ("Err" in outcome) {
          const { code, detail } = outcome.Err;
          return code === "model_changed" ? "outdated" : fail({ code, detail });
        }
        // Until it opens, the answers about the model before it still have to show.
        if (isOpening) {
          ownModel = model.current += 1;
          setOpening({ share: 1, canCancel: false });
        }
        await feed.reach(outcome.Ok);
        return "shown";
      };

      setError(null);
      if (isOpening) setOpening({ share: null, canCancel: true });
      if (isEdit) setPendingEdits((count) => count + 1);
      const outcome = sendRequest(command, payload);
      if (isOpening) {
        const pending: PendingModel = { keepsView, outcome, answer: null };
        pendingModels.current.push(pending);
        void outcome.then((answer) => (pending.answer = answer));
      }
      const isShown = outcome
        .then(show)
        .catch((cause: unknown) => fail(engineFailure(cause)))
        .finally(() => {
          if (isEdit) setPendingEdits((count) => count - 1);
          if (isOpening) setOpening(null);
        });
      const before = lastSent.current;
      lastSent.current = isShown.then(() => before);
      return isShown;
    },
    [feed],
  );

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
      (await send("edit_scene", { edit: kind, request: JSON.stringify(request) })) !== "failed",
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
    await lastSent.current;
  }, []);
  const hasOpenModel = useCallback(async () => {
    await feed.reach(0);
    return shownVersion.current !== 0;
  }, [feed]);
  const cancelOpening = useCallback(() => {
    invoke("cancel_opening").catch((cause: unknown) => setError(engineFailure(cause)));
  }, []);
  return {
    parts,
    openedModels,
    isAgentWorking,
    selectedId,
    selectPart,
    error,
    opening,
    history,
    isEdited: steps.canUndo || steps.canRedo || pendingEdits > 0,
    openModel,
    openProject,
    hasOpenModel,
    edit,
    previewTransform,
    settle,
    cancelOpening,
  };
}
