import { BufferAttribute, BufferGeometry } from "three";
import type { MeshData } from "./maix";

/** Builds a Three.js geometry over the arrays of an engine mesh, without copying them. */
export function createMeshGeometry(mesh: MeshData): BufferGeometry {
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new BufferAttribute(mesh.positions, 3));
  geometry.setAttribute("normal", new BufferAttribute(mesh.normals, 3));
  geometry.setAttribute("uv", new BufferAttribute(mesh.uvs, 2));
  geometry.setIndex(new BufferAttribute(mesh.indices, 1));
  return geometry;
}
