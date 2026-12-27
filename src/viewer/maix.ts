const MAGIC = "MAIX";
const VERSION = 1;
const HEADER_BYTES = 16;
const VERTEX_BYTES = 32;
const INDEX_BYTES = 4;

export interface MeshData {
  positions: Float32Array<ArrayBuffer>;
  normals: Float32Array<ArrayBuffer>;
  uvs: Float32Array<ArrayBuffer>;
  indices: Uint32Array<ArrayBuffer>;
}

function checkMagic(buffer: ArrayBuffer): void {
  const magic = String.fromCharCode(...new Uint8Array(buffer).subarray(0, MAGIC.length));
  if (magic !== MAGIC) throw new Error("Not a MAIX mesh");
}

function checkLength(expected: number, actual: number): void {
  if (actual !== expected) {
    throw new Error(`MAIX mesh has ${actual} bytes, expected ${expected}`);
  }
}

function checkIndices(indices: Uint32Array, vertexCount: number): void {
  const invalid = indices.find((index) => index >= vertexCount);
  if (invalid !== undefined) {
    throw new Error(`MAIX index ${invalid} is out of range for ${vertexCount} vertices`);
  }
}

/** Reads a MAIX mesh as views over the buffer, rejecting malformed data. */
export function decodeMaix(buffer: ArrayBuffer): MeshData {
  checkMagic(buffer);
  if (buffer.byteLength < HEADER_BYTES) checkLength(HEADER_BYTES, buffer.byteLength);
  const header = new DataView(buffer);
  const version = header.getUint32(4, true);
  if (version !== VERSION) {
    throw new Error(`Unsupported MAIX version ${version}, expected ${VERSION}`);
  }
  const vertexCount = header.getUint32(8, true);
  const indexCount = header.getUint32(12, true);
  checkLength(
    HEADER_BYTES + vertexCount * VERTEX_BYTES + indexCount * INDEX_BYTES,
    buffer.byteLength,
  );

  // Typed arrays use the machine byte order, which is little-endian on every supported platform.
  const positions = new Float32Array(buffer, HEADER_BYTES, vertexCount * 3);
  const normals = new Float32Array(buffer, HEADER_BYTES + vertexCount * 12, vertexCount * 3);
  const uvs = new Float32Array(buffer, HEADER_BYTES + vertexCount * 24, vertexCount * 2);
  const indices = new Uint32Array(buffer, HEADER_BYTES + vertexCount * VERTEX_BYTES, indexCount);
  checkIndices(indices, vertexCount);
  return { positions, normals, uvs, indices };
}
