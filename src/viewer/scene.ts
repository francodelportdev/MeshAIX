import type { BufferGeometry } from "three";
import { decodeMaix } from "./maix";
import { createMeshGeometry } from "./meshGeometry";

type Position = [x: number, y: number, z: number];

/** A part named in the response of `set_parts`. */
export interface PartSummary {
  part_id: string;
  alias: string;
  position: Position;
  /** If not, only the position may have changed. */
  mesh_changed: boolean;
}

export interface ScenePart {
  id: string;
  alias: string;
  position: Position;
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
    parts.map(async ({ part_id, alias, position, mesh_changed }) => ({
      id: part_id,
      alias,
      position,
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
