import { expect, it } from "vitest";
import type { ScenePart } from "../viewer/scene";
import { isNameTaken, isUsableName } from "./partName";

it("rejects the same names as the engine", () => {
  const good = ["Tapa", "Меч", "ガラス", "Ground 2", "7"];
  const bad = ["", "   ", "¡!", "---", "🗡️", "GROUND", " Gröund "];
  expect(good.filter(isUsableName)).toEqual(good);
  expect(bad.filter(isUsableName)).toEqual([]);
});

it("finds a repeated name although it is written in another way", () => {
  const parts = [
    { id: "a", name: "Cañón" },
    { id: "b", name: "Tapa" },
  ] as ScenePart[];
  expect(isNameTaken(" CANON ", "b", parts)).toBe(true);
  expect(isNameTaken("Cañón", "a", parts)).toBe(false);
  expect(isNameTaken("Cañón 2", "b", parts)).toBe(false);
});
