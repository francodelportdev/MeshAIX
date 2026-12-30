import { expect, it } from "vitest";
import { EXAMPLES, PART_NAMES } from "./examples";

it("has a Spanish name for every part of the examples, and no others", () => {
  const names = EXAMPLES.flatMap((example) => example.content.parts.map((part) => part.name));
  expect(Object.keys(PART_NAMES.es).sort()).toEqual([...new Set(names)].sort());
});
