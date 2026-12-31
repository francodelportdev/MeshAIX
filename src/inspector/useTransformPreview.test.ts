// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { PartPose, Pose, ScenePart } from "../viewer/scene";
import { useTransformPreview } from "./useTransformPreview";

const pose = (scale: number): Pose => ({ position: [0, 0, 0], rotation: [0, 0, 0], scale });
const PARTS = ["base", "lid", "other"].map(
  (id) => ({ id, pose: pose(1), ownRotation: [10, 0, 0], ownScale: 1 }) as unknown as ScenePart,
);

/** An engine that answers when the test says. */
function open() {
  const answers: ((poses: PartPose[]) => void)[] = [];
  const previewTransform = vi.fn<(request: object) => Promise<PartPose[]>>(
    () => new Promise((resolve) => answers.push(resolve)),
  );
  const edit = vi.fn(() => Promise.resolve(true));
  const { result } = renderHook(() => useTransformPreview(PARTS, { edit, previewTransform }));
  const answer = (scale: number) =>
    act(async () => {
      answers.shift()?.(["base", "lid"].map((part_id) => ({ part_id, pose: pose(scale) })));
      await Promise.resolve();
    });
  const scales = () => result.current.parts.map((part) => part.pose.scale);
  return { result, previewTransform, edit, answer, scales };
}

it("moves the whole group, and asks only for the last change while the engine is busy", async () => {
  const { result, previewTransform, answer, scales } = open();
  act(() => [110, 120, 130].forEach((scale) => result.current.preview("base", { scale })));
  await answer(1.1);
  expect(scales()).toEqual([1.1, 1.1, 1]);
  await answer(1.3);
  expect(scales()).toEqual([1.3, 1.3, 1]);
  expect(previewTransform.mock.calls).toEqual([
    [{ part_id: "base", scale: 110 }],
    [{ part_id: "base", scale: 130 }],
  ]);
});

it("shows the turn and scale that are being tried in the part, and not in its group", () => {
  const { result } = open();
  act(() => result.current.preview("base", { rotation: [null, 45, null] }));
  expect(result.current.parts.map((part) => part.ownRotation[1])).toEqual([45, 0, 0]);
  expect(result.current.parts[0].ownRotation[0]).toBe(10);
  act(() => result.current.preview("base", { scale: 150 }));
  expect(result.current.parts.map((part) => part.ownScale)).toEqual([1.5, 1, 1]);
});

it("ignores an answer that arrives after cancelling", async () => {
  const { result, answer, scales, edit } = open();
  act(() => result.current.preview("base", { scale: 150 }));
  act(() => result.current.cancel());
  await answer(1.5);
  expect(scales()).toEqual([1, 1, 1]);
  act(() => result.current.release());
  expect(edit).not.toHaveBeenCalled();
});

it("makes a single change when a drag ends, and then shows the model", async () => {
  const { result, answer, scales, edit } = open();
  act(() => result.current.preview("base", { scale: 150 }));
  await answer(1.5);
  await act(async () => {
    result.current.release();
    result.current.release();
    await Promise.resolve();
  });
  expect(edit.mock.calls).toEqual([["transform_part", { part_id: "base", scale: 150 }]]);
  expect(scales()).toEqual([1, 1, 1]);
  expect(result.current.tried).toBeNull();
});
