import type { ScenePart } from "../viewer/scene";

/** Finds the ID of the first part of a chain of parts that follow each other. */
function findRoot(part: ScenePart, byId: Map<string, ScenePart>): string {
  let root = part;
  for (let base = byId.get(root.follows ?? ""); base; base = byId.get(root.follows ?? "")) {
    root = base;
  }
  return root.id;
}

/** Tells whether the lowest point of the whole group of a part touches the floor. */
export function isGroupOnFloor(part: ScenePart, parts: ScenePart[]): boolean {
  const byId = new Map(parts.map((other) => [other.id, other]));
  const root = findRoot(part, byId);
  const group = parts.filter((other) => findRoot(other, byId) === root);
  return Math.min(...group.map((member) => member.bottom)) === 0;
}
