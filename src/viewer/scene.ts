import type { BufferGeometry } from "three";
import { decodeMaix } from "./maix";
import { createMeshGeometry } from "./meshGeometry";

/** A part named in the response of `set_parts`. */
export interface PartSummary {
  part_id: string;
  alias: string;
}

export interface ScenePart {
  id: string;
  alias: string;
  geometry: BufferGeometry;
}

/** Asks the engine for the mesh of each listed part, one message per part. */
export function loadParts(
  parts: PartSummary[],
  fetchMesh: (partId: string) => Promise<ArrayBuffer>,
): Promise<ScenePart[]> {
  return Promise.all(
    parts.map(async ({ part_id, alias }) => ({
      id: part_id,
      alias,
      geometry: createMeshGeometry(decodeMaix(await fetchMesh(part_id))),
    })),
  );
}

/** Replaces the parts that changed in their place, and adds the new ones at the end. */
export function mergeParts(current: ScenePart[], changed: ScenePart[]): ScenePart[] {
  const changes = new Map(changed.map((part) => [part.id, part]));
  const kept = current.map((part) => changes.get(part.id) ?? part);
  const known = new Set(current.map((part) => part.id));
  return [...kept, ...changed.filter((part) => !known.has(part.id))];
}
