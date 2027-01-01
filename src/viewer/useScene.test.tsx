// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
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
}

const sent = vi.hoisted((): Sent[] => []);
/** When the mesh with each ID arrives. The others do at once. */
const meshes = vi.hoisted(() => new Map<number | undefined, Promise<void>>());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, { meshId, outcome, progress }: Payload = {}) => {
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

/** Answers the oldest request, as the engine does. */
async function reply(parts: PartSummary[], order: string[], can_undo: boolean): Promise<void> {
  await act(async () => {
    sent.shift()?.answer({ Ok: { parts, order, can_undo, can_redo: !can_undo } });
    await new Promise((resolve) => setTimeout(resolve));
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
      answer({ Ok: { parts: [BODY], order: ["body"], can_undo: false, can_redo: false } });
      await Promise.resolve();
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
    const change = { part_id: "body" };
    act(() => void scene.current.edit("set_parts", change));
    act(() => void scene.current.edit("set_parts", change));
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
});
