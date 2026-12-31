import { expect, it } from "vitest";
import { parseColor, toHex, toHsv } from "./color";

it("gives back every color it takes", () => {
  const levels = ["00", "33", "5a", "80", "8a", "ff"];
  const colors = levels.flatMap((r) => levels.flatMap((g) => levels.map((b) => `#${r}${g}${b}`)));
  expect(colors.map((color) => toHex(toHsv(color)))).toEqual(colors);
});

it("finds the hue of a color", () => {
  expect(toHsv("#ff0000")).toEqual({ hue: 0, saturation: 1, value: 1 });
  expect(toHsv("#0000ff").hue).toBe(240);
  expect(toHsv("#808080").saturation).toBe(0);
});

it("reads colors as people type them", () => {
  expect(["#8A5A33", " 8a5a33 ", "#fa0"].map(parseColor)).toEqual([
    "#8a5a33",
    "#8a5a33",
    "#ffaa00",
  ]);
  expect(["", "red", "#12345", "#1234567"].map(parseColor)).toEqual([null, null, null, null]);
});
