/** The edges of a mesh that can be drawn to show its shape. */
export interface Edges {
  /** Both ends of each edge, 6 numbers per edge. */
  ends: Float32Array;
  /** Which way the faces at its sides look, 6 numbers per edge. */
  sides: Float32Array;
}

// The engine makes a turn smooth up to that of a circle with 16 sides, 22.5 degrees.
const SMOOTH_COSINE = Math.cos((23 * Math.PI) / 180);
const FLAT_COSINE = 1 - 1e-6;
const NONE = -1;

// Everything here uses plain arrays of numbers, because a part can have 150,000 edges and this runs
// while the user waits for the selection.

/** Numbers the points, so the vertices split by their normals or UVs count as one. */
function numberPoints(positions: Float32Array): Int32Array {
  const points = new Int32Array(positions.length / 3);
  const mask = 2 ** Math.ceil(Math.log2(points.length * 2 + 1)) - 1;
  const table = new Int32Array(mask + 1).fill(NONE);
  const values = new Float32Array(3);
  const bits = new Uint32Array(values.buffer);
  for (let vertex = 0; vertex < points.length; vertex++) {
    const at = vertex * 3;
    // Adding 0 turns -0 into 0, which is the same place with other bits.
    for (let axis = 0; axis < 3; axis++) values[axis] = positions[at + axis] + 0;
    let hash = Math.imul(bits[0], 0x9e3779b1) ^ Math.imul(bits[1], 0x85ebca77);
    hash = Math.imul(hash ^ (hash >>> 15) ^ bits[2], 0xc2b2ae3d);
    let slot = (hash ^ (hash >>> 16)) & mask;
    while (table[slot] !== NONE && !isSamePlace(positions, table[slot] * 3, at)) {
      slot = (slot + 1) & mask;
    }
    if (table[slot] === NONE) table[slot] = vertex;
    points[vertex] = table[slot];
  }
  return points;
}

function isSamePlace(positions: Float32Array, a: number, b: number): boolean {
  return (
    positions[a] === positions[b] &&
    positions[a + 1] === positions[b + 1] &&
    positions[a + 2] === positions[b + 2]
  );
}

/** Finds which way each triangle looks. One without area gives zeros. */
function findNormals(positions: Float32Array, indices: Uint32Array): Float64Array {
  const normals = new Float64Array(indices.length);
  for (let index = 0; index < indices.length; index += 3) {
    const [a, b, c] = [indices[index] * 3, indices[index + 1] * 3, indices[index + 2] * 3];
    const ux = positions[b] - positions[a];
    const uy = positions[b + 1] - positions[a + 1];
    const uz = positions[b + 2] - positions[a + 2];
    const vx = positions[c] - positions[a];
    const vy = positions[c + 1] - positions[a + 1];
    const vz = positions[c + 2] - positions[a + 2];
    const [x, y, z] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    const length = Math.sqrt(x * x + y * y + z * z);
    if (length === 0) continue;
    normals[index] = x / length;
    normals[index + 1] = y / length;
    normals[index + 2] = z / length;
  }
  return normals;
}

/**
 * Finds the edges between faces that are not flat with each other.
 *
 * The sides of a sharp edge are stored as opposites, so it counts as an outline from everywhere.
 * The others are an outline only when one side faces the camera and the other does not.
 */
export function findEdges(positions: Float32Array, indices: Uint32Array): Edges {
  const points = numberPoints(positions);
  const normals = findNormals(positions, indices);
  // The edges that start at each point, as a list: the first one, and the one after each.
  const first = new Int32Array(points.length).fill(NONE);
  const next = new Int32Array(indices.length);
  const farEnd = new Int32Array(indices.length);
  /** The triangle of each edge that still waits for the one at its other side. */
  const waiting = new Int32Array(indices.length);
  let known = 0;
  // Each edge takes two corners.
  const ends = new Float32Array(indices.length * 3);
  const sides = new Float32Array(indices.length * 3);
  let length = 0;

  for (let corner = 0; corner < indices.length; corner++) {
    const face = corner - (corner % 3);
    if (normals[face] === 0 && normals[face + 1] === 0 && normals[face + 2] === 0) continue;
    const from = points[indices[corner]];
    const to = points[indices[corner === face + 2 ? face : corner + 1]];
    const [start, end] = from < to ? [from, to] : [to, from];
    let edge = first[start];
    while (edge !== NONE && farEnd[edge] !== end) edge = next[edge];
    if (edge === NONE) {
      edge = known++;
      farEnd[edge] = end;
      next[edge] = first[start];
      first[start] = edge;
      waiting[edge] = face;
      continue;
    }
    const other = waiting[edge];
    waiting[edge] = other === NONE ? face : NONE;
    if (other === NONE) continue;
    let cosine = 0;
    for (let axis = 0; axis < 3; axis++) cosine += normals[face + axis] * normals[other + axis];
    if (cosine > FLAT_COSINE) continue;
    const isSharp = cosine < SMOOTH_COSINE;
    for (let axis = 0; axis < 3; axis++) {
      ends[length + axis] = positions[from * 3 + axis];
      ends[length + 3 + axis] = positions[to * 3 + axis];
      sides[length + axis] = normals[face + axis];
      sides[length + 3 + axis] = isSharp ? -normals[face + axis] : normals[other + axis];
    }
    length += 6;
  }
  return { ends: ends.slice(0, length), sides: sides.slice(0, length) };
}
