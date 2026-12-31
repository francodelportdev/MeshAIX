import { expect, it } from "vitest";
import { describeDrag } from "./DragReadout";

it("writes how far a drag went, in each language", () => {
  expect(describeDrag("move", 0.25, "es")).toBe("+0,25 m");
  expect(describeDrag("move", -0.1, "en")).toBe("−0.1 m");
  expect(describeDrag("move", 0.0001, "es")).toBe("0 m");
  expect(describeDrag("turn", 15, "es")).toBe("+15°");
  expect(describeDrag("scale", 150, "es")).toBe("150 %");
});
