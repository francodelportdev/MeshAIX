import type { BufferGeometry } from "three";
import { decodeMaix } from "./maix";
import { createMeshGeometry } from "./meshGeometry";

type Vector = [x: number, y: number, z: number];

/** Where a part is in the model, with everything its bases do to it. */
export interface Pose {
  position: Vector;
  /** Degrees around each axis, as `THREE.Euler` with order `XYZ`. */
  rotation: Vector;
  scale: number;
}

/** How much space something takes in the model, in meters. */
export interface Extent {
  size: Vector;
  bounds: { min: Vector; max: Vector };
}

/** A possible mistake in the model, which does not block a change. */
export interface Warning {
  type: "floating" | "overlap" | "incomplete";
  part_ids: string[];
  message: string;
}

/** The response of `set_parts` and `transform_part`. */
export interface ChangedParts {
  parts: PartSummary[];
  model: Extent;
  /** Up to 10, with the parts that changed first. */
  warnings: Warning[];
  /** How many more there are. */
  warnings_left_out: number;
}

/** A part named in a response. */
export interface PartSummary extends Extent {
  part_id: string;
  alias: string;
  pose: Pose;
  /** If not, only the pose may have changed. */
  mesh_changed: boolean;
}

export interface ScenePart {
  id: string;
  alias: string;
  size: Vector;
  pose: Pose;
  geometry: BufferGeometry;
}

/** A part that changed, without a geometry if it only moved. */
export interface PartUpdate extends Omit<ScenePart, "geometry"> {
  geometry: BufferGeometry | null;
}

/** Asks the engine for the mesh of each part that has a new one, one message per part. */
export function loadUpdates(
  parts: PartSummary[],
  fetchMesh: (partId: string) => Promise<ArrayBuffer>,
): Promise<PartUpdate[]> {
  return Promise.all(
    parts.map(async ({ part_id, alias, size, pose, mesh_changed }) => ({
      id: part_id,
      alias,
      size,
      pose,
      geometry: mesh_changed ? createMeshGeometry(decodeMaix(await fetchMesh(part_id))) : null,
    })),
  );
}

/** Updates the parts that changed in their place, and adds the new ones at the end. */
export function mergeParts(current: ScenePart[], updates: PartUpdate[]): ScenePart[] {
  const updatesById = new Map(updates.map((update) => [update.id, update]));
  const kept = current.map((part) => {
    const update = updatesById.get(part.id);
    return update ? { ...update, geometry: update.geometry ?? part.geometry } : part;
  });
  const known = new Set(current.map((part) => part.id));
  const added = updates.flatMap(({ geometry, ...part }) =>
    geometry && !known.has(part.id) ? [{ ...part, geometry }] : [],
  );
  return [...kept, ...added];
}
