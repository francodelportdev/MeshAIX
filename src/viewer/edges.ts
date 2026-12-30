/** The edges of a mesh that can be drawn to show its shape. */
export interface Edges {
  /** Both ends of each edge, 6 numbers per edge. */
  ends: Float32Array;
  /** Which way the faces at its sides look, 6 numbers per edge. */
  sides: Float32Array;
}

type Vector = [x: number, y: number, z: number];

// The engine makes a turn smooth up to that of a circle with 16 sides, 22.5 degrees.
const SMOOTH_COSINE = Math.cos((23 * Math.PI) / 180);
const FLAT_COSINE = 1 - 1e-6;

/** Numbers the points, so the vertices split by their normals or UVs count as one. */
function numberPoints(positions: Float32Array): Uint32Array {
  const known = new Map<string, number>();
  const points = new Uint32Array(positions.length / 3);
  for (let vertex = 0; vertex < points.length; vertex++) {
    const key = positions.subarray(vertex * 3, vertex * 3 + 3).join();
    const point = known.get(key) ?? vertex;
    known.set(key, point);
    points[vertex] = point;
  }
  return points;
}

function faceNormal(positions: Float32Array, a: number, b: number, c: number): Vector | null {
  const along = (from: number, to: number, axis: number) =>
    positions[to * 3 + axis] - positions[from * 3 + axis];
  const [ux, uy, uz] = [along(a, b, 0), along(a, b, 1), along(a, b, 2)];
  const [vx, vy, vz] = [along(a, c, 0), along(a, c, 1), along(a, c, 2)];
  const normal: Vector = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
  const length = Math.hypot(...normal);
  return length > 0 ? (normal.map((value) => value / length) as Vector) : null;
}

/**
 * Finds the edges between faces that are not flat with each other.
 *
 * The sides of a sharp edge are stored as opposites, so it counts as an outline from everywhere.
 * The others are an outline only when one side faces the camera and the other does not.
 */
export function findEdges(positions: Float32Array, indices: Uint32Array): Edges {
  const points = numberPoints(positions);
  const open = new Map<number, Vector>();
  const ends: number[] = [];
  const sides: number[] = [];
  const add = (from: number, to: number, side: Vector, other: Vector) => {
    ends.push(...positions.subarray(from * 3, from * 3 + 3));
    ends.push(...positions.subarray(to * 3, to * 3 + 3));
    sides.push(...side, ...other);
  };

  for (let index = 0; index < indices.length; index += 3) {
    const corners = [0, 1, 2].map((corner) => points[indices[index + corner]]);
    const normal = faceNormal(positions, corners[0], corners[1], corners[2]);
    if (!normal) continue;
    const opposite = normal.map((value) => -value) as Vector;
    corners.forEach((from, corner) => {
      const to = corners[(corner + 1) % 3];
      const key = Math.min(from, to) * points.length + Math.max(from, to);
      const other = open.get(key);
      if (!other) {
        open.set(key, normal);
        return;
      }
      open.delete(key);
      const cosine = normal[0] * other[0] + normal[1] * other[1] + normal[2] * other[2];
      if (cosine > FLAT_COSINE) return;
      add(from, to, normal, cosine < SMOOTH_COSINE ? opposite : other);
    });
  }
  return { ends: new Float32Array(ends), sides: new Float32Array(sides) };
}
