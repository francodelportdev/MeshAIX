// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModelUpdate } from "./modelFeed";
import type { PartSummary } from "./scene";
import { useScene } from "./useScene";

interface Sent {
  command: string;
  answer: (outcome: object) => void;
  tellProgress?: (progress: { built: number; total: number }) => void;
}

interface Payload {
  meshId?: number;
  outcome?: { answer: Sent["answer"] };
  progress?: { answer: Sent["tellProgress"] };
  updates?: { answer: (update: ModelUpdate) => void };
}

const sent = vi.hoisted((): Sent[] => []);
/** The model as the engine has it, with the connections of the page. */
const engine = vi.hoisted(() => ({
  version: 0,
  parts: [] as PartSummary[],
  can_undo: false,
  is_agent_working: false,
  watchers: [] as ((update: ModelUpdate) => void)[],
  isReachable: true,
}));
/** When the mesh with each ID arrives. The others do at once. */
const meshes = vi.hoisted(() => new Map<number | undefined, Promise<void>>());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, { meshId, outcome, progress, updates }: Payload = {}) => {
    if (updates) {
      if (!engine.isReachable) return Promise.reject(new Error("no engine"));
      engine.watchers.push(updates.answer);
      updates.answer(wholeModel());
    }
    if (outcome) sent.push({ command, answer: outcome.answer, tellProgress: progress?.answer });
    return (meshes.get(meshId) ?? Promise.resolve()).then(() => new ArrayBuffer(1));
  },
  Channel: class {
    constructor(readonly answer: unknown) {}
  },
}));
vi.mock("./maix", () => ({ decodeMaix: () => ({}) }));
vi.mock("./meshGeometry", () => ({ createMeshGeometry: () => ({ dispose: vi.fn() }) }));

const [BODY, LID] = ["body", "lid"].map(
  (name, index) =>
    ({
      part_id: name,
      name,
      alias: name,
      mesh_id: index,
      bounds: { min: [0, 0, 0] },
    }) as PartSummary,
);
const MODEL = { content: {}, materials: [], names: {}, projectName: "Boat" };

/** Keeps a mesh from arriving until the function that it gives is called. */
function holdMesh(meshId: number): () => Promise<void> {
  let arrive = () => {};
  meshes.set(meshId, new Promise((resolve) => (arrive = resolve)));
  return () =>
    act(async () => {
      arrive();
      await new Promise((resolve) => setTimeout(resolve));
    });
}

/** Lets everything that started go on. */
const wait = () => new Promise((resolve) => setTimeout(resolve));

function wholeModel(): ModelUpdate {
  const { version, parts, can_undo, is_agent_working } = engine;
  const order = parts.map((part) => part.part_id);
  const steps = { can_undo, can_redo: !can_undo, is_agent_working };
  return { version, kind: "whole", parts, order, ...steps };
}

/** Changes the model in the engine, and gives the update that tells it. */
function change(
  parts: PartSummary[],
  order: string[],
  can_undo = true,
  kind: ModelUpdate["kind"] = "change",
): ModelUpdate {
  const known = new Map([...engine.parts, ...parts].map((part) => [part.part_id, part]));
  engine.version += 1;
  engine.parts = order.flatMap((id) => known.get(id) ?? []);
  engine.can_undo = can_undo;
  const steps = { can_undo, can_redo: !can_undo, is_agent_working: engine.is_agent_working };
  return { version: engine.version, kind, parts, order, ...steps };
}

/** Sends an update to the page, through its last connection. */
function tell(update: ModelUpdate): Promise<void> {
  return act(async () => {
    engine.watchers.at(-1)?.(update);
    await wait();
  });
}

/** Does the oldest request and answers it, as the engine does. */
async function reply(parts: PartSummary[], order: string[], can_undo: boolean): Promise<void> {
  const request = sent.shift();
  const kind = request?.command.startsWith("open") ? "opened" : "change";
  await tell(change(parts, order, can_undo, kind));
  await act(async () => {
    request?.answer({ Ok: engine.version });
    await wait();
  });
}

async function openScene() {
  const { result } = renderHook(() => useScene());
  act(() => void result.current.openModel(MODEL, false, 0));
  await reply([BODY, LID], ["body", "lid"], false);
  return result;
}

describe("edited scene", () => {
  beforeEach(() => {
    sent.length = 0;
    meshes.clear();
    Object.assign(engine, { version: 0, parts: [], can_undo: false, watchers: [] });
    engine.is_agent_working = false;
    engine.isReachable = true;
  });

  it("keeps the selection while the part exists, and the camera always", async () => {
    const scene = await openScene();
    act(() => scene.current.selectPart("lid"));
    act(() => void scene.current.edit("delete_part", { part_id: "body" }));
    await reply([], ["lid"], true);
    expect(scene.current.selectedId).toBe("lid");
    act(() => scene.current.history.undo());
    await reply([BODY], ["body", "lid"], false);
    expect(scene.current.parts.map((part) => part.id)).toEqual(["body", "lid"]);
    expect(scene.current.selectedId).toBe("lid");

    act(() => void scene.current.edit("delete_part", { part_id: "lid" }));
    await reply([], ["body"], true);
    expect(scene.current.selectedId).toBe("body");
    expect(scene.current.openedModels).toBe(1);
  });

  it("selects the next part after deleting the selected one, and none when it was the only one", async () => {
    const scene = await openScene();
    act(() => scene.current.selectPart("body"));
    act(() => void scene.current.edit("delete_part", { part_id: "body" }));
    await reply([], ["lid"], true);
    expect(scene.current.selectedId).toBe("lid");
    act(() => void scene.current.edit("delete_part", { part_id: "lid" }));
    await reply([], [], true);
    expect(scene.current.selectedId).toBeNull();
  });

  it("counts as edited from the moment a change is sent", async () => {
    const scene = await openScene();
    act(() => scene.current.history.undo());
    expect(scene.current.history.canUndo).toBe(false);
    act(() => void scene.current.edit("reset_part", { part_id: "lid" }));
    expect(scene.current.isEdited).toBe(true);
  });

  it("still shows a change that arrived before a model that did not open", async () => {
    const scene = await openScene();
    act(() => void scene.current.edit("set_parts", { part_id: "lid" }));
    const finishMesh = holdMesh(11);
    let ending: Promise<string> | undefined;
    act(() => {
      ending = scene.current.openProject({ from: "picked" }, 0);
    });
    await reply([{ ...LID, mesh_id: 11 }], ["lid"], true);
    act(() => sent.shift()?.answer({ Err: { code: "model_changed", detail: "" } }));
    await finishMesh();
    expect(await ending).toBe("outdated");
    expect(scene.current.parts.map((part) => part.meshId)).toEqual([11]);
    expect(scene.current.error).toBeNull();
  });

  it("tells how much of a project is built, until it is on screen", async () => {
    const scene = await openScene();
    expect(scene.current.opening).toBeNull();
    act(() => void scene.current.openProject({ from: "picked" }, 0));
    expect(scene.current.opening).toEqual({ share: null, canCancel: true });
    const { tellProgress, answer } = sent[0];
    act(() => tellProgress?.({ built: 1, total: 4 }));
    expect(scene.current.opening).toEqual({ share: 0.25, canCancel: true });
    const finishMesh = holdMesh(BODY.mesh_id);
    await act(async () => {
      engine.watchers.at(-1)?.(change([BODY], ["body"], false, "opened"));
      answer({ Ok: engine.version });
      await wait();
    });
    // The engine has it already, and only the meshes are missing.
    expect(scene.current.opening).toEqual({ share: 1, canCancel: false });
    act(() => tellProgress?.({ built: 2, total: 4 }));
    expect(scene.current.opening).toEqual({ share: 1, canCancel: false });
    await finishMesh();
    expect(scene.current.opening).toBeNull();
    expect(scene.current.parts).toHaveLength(1);
  });

  it("shows the changes in order, although the mesh of the first one arrives last", async () => {
    const scene = await openScene();
    const request = { part_id: "body" };
    act(() => void scene.current.edit("set_parts", request));
    act(() => void scene.current.edit("set_parts", request));
    const finishFirst = holdMesh(11);
    await reply([{ ...BODY, mesh_id: 11 }], ["body", "lid"], true);
    await reply([{ ...BODY, mesh_id: 12 }], ["body", "lid"], true);
    expect(scene.current.parts[0].meshId).toBe(BODY.mesh_id);
    await finishFirst();
    expect(scene.current.parts[0].meshId).toBe(12);
  });

  it("frees a mesh when the last part that shows it goes", async () => {
    const copy = { ...LID, part_id: "copy" };
    const { result: scene } = renderHook(() => useScene());
    act(() => void scene.current.openModel(MODEL, false, 0));
    await reply([BODY, LID, copy], ["body", "lid", "copy"], false);
    const [body, lid] = scene.current.parts.map((part) => vi.spyOn(part.geometry, "dispose"));

    act(() => void scene.current.edit("set_parts", { part_id: "body" }));
    await reply([{ ...BODY, mesh_id: 11 }], ["body", "lid", "copy"], true);
    expect(body).toHaveBeenCalledOnce();
    const newBody = vi.spyOn(scene.current.parts[0].geometry, "dispose");

    act(() => void scene.current.edit("delete_part", { part_id: "lid" }));
    await reply([], ["body", "copy"], true);
    expect(lid).not.toHaveBeenCalled();
    act(() => void scene.current.edit("delete_part", { part_id: "copy" }));
    await reply([], ["body"], true);
    expect(lid).toHaveBeenCalledOnce();

    expect(newBody).not.toHaveBeenCalled();
    act(() => void scene.current.openProject({ from: "new" }, 0));
    await reply([], [], false);
    expect(newBody).toHaveBeenCalledOnce();
  });

  it("keeps everything as it was when the model that is opening is cancelled", async () => {
    const scene = await openScene();
    act(() => scene.current.selectPart("lid"));
    act(() => void scene.current.edit("reset_part", { part_id: "body" }));
    await reply([], ["body", "lid"], true);
    const { parts, history } = scene.current;

    let ending: Promise<string> | undefined;
    act(() => {
      ending = scene.current.openProject({ from: "picked" }, 0);
    });
    act(() => scene.current.cancelOpening());
    await act(async () => {
      sent.shift()?.answer({ Err: { code: "cancelled", detail: "" } });
      await ending;
    });
    expect(await ending).toBe("cancelled");
    expect(scene.current.parts).toBe(parts);
    expect(scene.current).toMatchObject({
      history,
      selectedId: "lid",
      openedModels: 1,
      opening: null,
      error: null,
    });

    // The next answers are still about this model.
    act(() => void scene.current.edit("delete_part", { part_id: "body" }));
    await reply([], ["lid"], true);
    expect(scene.current.parts.map((part) => part.id)).toEqual(["lid"]);
  });

  it("drops a change of the old model that arrives after opening another", async () => {
    const scene = await openScene();
    act(() => void scene.current.openProject({ from: "new" }, 0));
    act(() => void scene.current.edit("delete_part", { part_id: "body" }));
    await reply([], [], false);
    await act(async () => {
      sent.shift()?.answer({ Err: { code: "unknown_part", detail: "body" } });
      await Promise.resolve();
    });
    expect(scene.current.parts).toEqual([]);
    expect(scene.current.error).toBeNull();
  });

  it("says nothing about a request that the user cancelled", async () => {
    const scene = await openScene();
    act(() => void scene.current.edit("reset_part", { part_id: "lid" }));
    await act(async () => {
      sent.shift()?.answer({ Err: { code: "cancelled", detail: "" } });
      await Promise.resolve();
    });
    expect(scene.current.error).toBeNull();
    act(() => void scene.current.edit("rename_part", { part_id: "lid", name: "?" }));
    await act(async () => {
      sent.shift()?.answer({ Err: { code: "invalid_name", detail: "name" } });
      await Promise.resolve();
    });
    expect(scene.current.error).toEqual({ code: "invalid_name", detail: "name" });
  });

  it("shows once and in order the changes of the agent and the ones of the user", async () => {
    const scene = await openScene();
    const finishFirst = holdMesh(11);
    let isDone: Promise<boolean> | undefined;
    act(() => {
      isDone = scene.current.edit("set_parts", { part_id: "lid" });
    });
    await tell(change([{ ...BODY, mesh_id: 11 }], ["body", "lid"]));
    await reply([{ ...LID, mesh_id: 21 }], ["body", "lid"], true);
    await tell(change([{ ...BODY, mesh_id: 12 }], ["body", "lid"]));
    expect(scene.current.parts.map((part) => part.meshId)).toEqual([0, 1]);
    await finishFirst();
    expect(await isDone).toBe(true);
    expect(scene.current.parts.map((part) => part.meshId)).toEqual([12, 21]);
    expect(scene.current.history).toMatchObject({ canUndo: true, canRedo: false });
    expect(engine.watchers).toHaveLength(1);
  });

  it("waits for its change, although the answer arrives first", async () => {
    const scene = await openScene();
    const update = change([{ ...LID, mesh_id: 21 }], ["body", "lid"]);
    const isDone = vi.fn();
    await act(async () => {
      void scene.current.edit("set_parts", { part_id: "lid" }).then(isDone);
      sent.shift()?.answer({ Ok: engine.version });
      await wait();
    });
    expect(isDone).not.toHaveBeenCalled();
    await tell(update);
    expect(isDone).toHaveBeenCalledWith(true);
    expect(scene.current.parts[1].meshId).toBe(21);
  });

  it("catches up after losing a change, and keeps the view and the selection", async () => {
    const scene = await openScene();
    act(() => scene.current.selectPart("lid"));
    const [body] = scene.current.parts;
    change([{ ...LID, mesh_id: 21 }], ["body", "lid"]);
    await tell(change([], ["body", "lid"]));
    expect(engine.watchers).toHaveLength(2);
    expect(scene.current.parts.map((part) => part.meshId)).toEqual([0, 21]);
    expect(scene.current.parts[0].geometry).toBe(body.geometry);
    expect(scene.current).toMatchObject({ selectedId: "lid", openedModels: 1, error: null });

    // The old connection says nothing more, and the new one goes on.
    const update = change([{ ...LID, mesh_id: 22 }], ["body", "lid"]);
    act(() => engine.watchers[0](update));
    await tell(update);
    expect(engine.watchers).toHaveLength(2);
    expect(scene.current.parts[1].meshId).toBe(22);
  });

  it("catches up when the last change never arrives", async () => {
    const scene = await openScene();
    vi.useFakeTimers();
    try {
      const isDone = vi.fn();
      change([], ["lid"]);
      await act(async () => {
        void scene.current.edit("delete_part", { part_id: "body" }).then(isDone);
        sent.shift()?.answer({ Ok: engine.version });
        await vi.advanceTimersByTimeAsync(6000);
      });
      expect(isDone).toHaveBeenCalledWith(true);
      expect(scene.current.parts.map((part) => part.id)).toEqual(["lid"]);
      expect(vi.getTimerCount()).toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("catches up after a mesh fails, and explains it only if it fails again", async () => {
    const scene = await openScene();
    const lost = Promise.reject(new Error("lost"));
    // It waits until the page asks for it.
    lost.catch(() => {});
    meshes.set(21, lost);
    const update = change([{ ...LID, mesh_id: 21 }], ["body", "lid"]);
    const isDone = vi.fn();
    await act(async () => {
      void scene.current.edit("set_parts", { part_id: "lid" }).then(isDone);
      sent.shift()?.answer({ Ok: engine.version });
      await wait();
    });
    await tell(update);
    expect(engine.watchers).toHaveLength(2);
    expect(isDone).toHaveBeenCalledWith(false);
    expect(scene.current.error).toEqual({ code: "engine_stopped", detail: "Error: lost" });

    meshes.clear();
    await tell(change([], ["body", "lid"]));
    expect(scene.current.parts.map((part) => part.meshId)).toEqual([0, 21]);
  });

  it("shows the model that the engine has when the page loads again", async () => {
    change([BODY, LID], ["body", "lid"]);
    const { result: scene, unmount } = renderHook(() => useScene());
    await act(wait);
    expect(scene.current.parts.map((part) => part.id)).toEqual(["body", "lid"]);
    expect(scene.current.openedModels).toBe(1);
    expect(scene.current.history.canUndo).toBe(true);
    expect(await scene.current.hasOpenModel()).toBe(true);

    unmount();
    // Nobody is there to ask for the one that is missing.
    change([], ["lid"]);
    act(() => engine.watchers[0](change([], ["lid"])));
    expect(engine.watchers).toHaveLength(1);
  });

  it("tells when the engine has no model yet, or cannot be reached", async () => {
    const { result: scene } = renderHook(() => useScene());
    expect(await act(() => scene.current.hasOpenModel())).toBe(false);
    engine.isReachable = false;
    const { result: broken } = renderHook(() => useScene());
    await expect(broken.current.hasOpenModel()).rejects.toThrow("no engine");
  });

  it("treats the next model as a new one, although its update was lost", async () => {
    const scene = await openScene();
    act(() => scene.current.selectPart("lid"));
    act(() => void scene.current.openProject({ from: "picked" }, 0));
    change([{ ...BODY, part_id: "hull" }], ["hull"], false, "opened");
    await act(async () => {
      sent.shift()?.answer({ Ok: engine.version });
      await wait();
    });
    await tell(change([], ["hull"]));
    expect(scene.current.parts.map((part) => part.id)).toEqual(["hull"]);
    expect(scene.current).toMatchObject({ selectedId: null, openedModels: 2, opening: null });
  });

  it("knows when the agent works, also if it misses the start or the end", async () => {
    const scene = await openScene();
    for (const isWorking of [true, false]) {
      engine.is_agent_working = isWorking;
      await tell(change([], ["body", "lid"]));
      expect(scene.current.isAgentWorking).toBe(isWorking);
    }
    for (const isWorking of [true, false]) {
      engine.is_agent_working = isWorking;
      change([], ["body", "lid"]);
      await tell(change([], ["body", "lid"]));
      expect(scene.current.isAgentWorking).toBe(isWorking);
    }
  });

  it("drops a change that arrives after the agent starts, without an error", async () => {
    const scene = await openScene();
    const refusal = { Err: { code: "agent_working" as const, detail: "working" } };
    let isFine: boolean | undefined;
    await act(async () => {
      const edit = scene.current.edit("set_parts", { part_id: "lid" });
      sent.shift()?.answer(refusal);
      isFine = await edit;
    });
    expect(isFine).toBe(true);
    expect(scene.current.error).toBeNull();

    await act(async () => {
      const opening = scene.current.openProject({ from: "new" }, 0);
      sent.shift()?.answer(refusal);
      expect(await opening).toBe("failed");
    });
    expect(scene.current.error?.code).toBe("agent_working");

    const example = { content: {}, materials: [], names: {}, projectName: "Chest" };
    await act(async () => {
      const opening = scene.current.openModel(example, false, 0);
      sent.shift()?.answer(refusal);
      expect(await opening).toBe("failed");
    });
    expect(scene.current.error?.code).toBe("agent_working");
  });
});
