import { useCallback, useMemo, useRef, useState } from "react";
import type { Pose, ScenePart } from "../viewer/scene";
import type { SceneView } from "../viewer/useScene";

type Axes = [x: number | null, y: number | null, z: number | null];

/** Builds the axes of a change that touches only one, from 0 to 2. */
export function changeAxis(axis: number, value: number): Axes {
  return [axis === 0 ? value : null, axis === 1 ? value : null, axis === 2 ? value : null];
}

/** A change as `transform_part` takes it. An axis that is null keeps its exact value. */
export interface TransformChange {
  /** Meters in the model. */
  position?: Axes;
  /** Its own, in degrees. */
  rotation?: Axes;
  /** Its own, in percent. */
  scale?: number;
}

/** A change that is being tried on a part. */
export interface TriedTransform {
  partId: string;
  change: TransformChange;
}

export interface TransformPreview {
  tried: TriedTransform | null;
  /** The parts of the model, where the change that is being tried leaves them. */
  parts: ScenePart[];
  /** Shows a change without making it. */
  preview: (partId: string, change: TransformChange) => void;
  /** Goes back to the model as it is. */
  cancel: () => void;
  /** Makes the change that is shown, when a drag ends. Without one, does nothing. */
  release: () => void;
  /** Makes a change, as one step to undo. Tells whether it could. */
  commit: (partId: string, change: TransformChange) => Promise<boolean>;
}

/** Writes the turn and scale that are being tried in the part, so everything shows the same. */
function withOwnValues(part: ScenePart, { rotation, scale }: TransformChange): ScenePart {
  const [x, y, z] = part.ownRotation;
  return {
    ...part,
    ownRotation: [rotation?.[0] ?? x, rotation?.[1] ?? y, rotation?.[2] ?? z],
    ownScale: scale === undefined ? part.ownScale : scale / 100,
  };
}

/** Shows where a change leaves a part and its group. The engine calculates it, so it is exact. */
export function useTransformPreview(
  parts: ScenePart[],
  { edit, previewTransform }: Pick<SceneView, "edit" | "previewTransform">,
): TransformPreview {
  const [tried, setTried] = useState<TriedTransform | null>(null);
  const [poses, setPoses] = useState<ReadonlyMap<string, Pose> | null>(null);
  const latest = useRef<TriedTransform | null>(null);
  const isAsking = useRef(false);
  const released = useRef<TriedTransform | null>(null);

  const askLatest = useCallback(async () => {
    if (isAsking.current) return;
    isAsking.current = true;
    let asked: TriedTransform | null = null;
    // While the engine answers, the mouse may move many times, and only the last one matters.
    while (latest.current && latest.current !== asked) {
      asked = latest.current;
      const found = await previewTransform({ part_id: asked.partId, ...asked.change });
      const isCurrent = latest.current?.partId === asked.partId;
      if (found && isCurrent) setPoses(new Map(found.map((part) => [part.part_id, part.pose])));
    }
    isAsking.current = false;
  }, [previewTransform]);

  const show = useCallback((next: TriedTransform | null) => {
    latest.current = next;
    setTried(next);
    if (!next) setPoses(null);
  }, []);

  const preview = useCallback(
    (partId: string, change: TransformChange) => {
      show({ partId, change });
      void askLatest();
    },
    [show, askLatest],
  );
  const cancel = useCallback(() => show(null), [show]);

  const commit = useCallback(
    async (partId: string, change: TransformChange) => {
      const atRelease = latest.current;
      const isDone = await edit("transform_part", { part_id: partId, ...change });
      // Kept until the engine answers, or the part would jump back. A new drag replaces it.
      if (latest.current === atRelease) show(null);
      return isDone;
    },
    [edit, show],
  );

  const release = useCallback(() => {
    const dragged = latest.current;
    // The end of a drag may be told twice.
    if (!dragged || dragged === released.current) return;
    released.current = dragged;
    void commit(dragged.partId, dragged.change);
  }, [commit]);

  const moved = useMemo(
    () =>
      poses ? parts.map((part) => ({ ...part, pose: poses.get(part.id) ?? part.pose })) : parts,
    [parts, poses],
  );
  const shown = useMemo(
    () =>
      tried
        ? moved.map((part) => (part.id === tried.partId ? withOwnValues(part, tried.change) : part))
        : moved,
    [moved, tried],
  );
  return { tried, parts: shown, preview, cancel, release, commit };
}
