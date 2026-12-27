/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import expected from "../../crates/meshaix-geometry/tests/fixtures/cube.json";
import { decodeMaix } from "./maix";

const FIXTURE = new URL("../../crates/meshaix-geometry/tests/fixtures/cube.maix", import.meta.url);

function readCube(): ArrayBuffer {
  return new Uint8Array(readFileSync(FIXTURE)).buffer;
}

function cubeWithWord(offset: number, word: number): ArrayBuffer {
  const buffer = readCube();
  new DataView(buffer).setUint32(offset, word, true);
  return buffer;
}

describe("decodeMaix", () => {
  it("decodes the shared example", () => {
    const mesh = decodeMaix(readCube());
    expect(Array.from(mesh.positions)).toEqual(expected.positions.flat());
    expect(Array.from(mesh.normals)).toEqual(expected.normals.flat());
    expect(Array.from(mesh.uvs)).toEqual(expected.uvs.flat());
    expect(Array.from(mesh.indices)).toEqual(expected.indices);
  });

  it("rejects a wrong magic", () => {
    expect(() => decodeMaix(cubeWithWord(0, 0))).toThrow("Not a MAIX mesh");
  });

  it("rejects an unsupported version", () => {
    expect(() => decodeMaix(cubeWithWord(4, 2))).toThrow("Unsupported MAIX version 2");
  });

  it("rejects data cut at any point", () => {
    const cube = readCube();
    for (let length = 0; length < cube.byteLength; length++) {
      expect(() => decodeMaix(cube.slice(0, length))).toThrow(/Not a MAIX mesh|bytes, expected/);
    }
  });

  it("rejects counts larger than the data", () => {
    expect(() => decodeMaix(cubeWithWord(8, 0xffffffff))).toThrow("bytes, expected");
  });

  it("rejects an index out of range", () => {
    const lastIndex = readCube().byteLength - 4;
    expect(() => decodeMaix(cubeWithWord(lastIndex, 24))).toThrow(
      "MAIX index 24 is out of range for 24 vertices",
    );
  });
});
