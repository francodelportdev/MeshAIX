import { expect, it } from "vitest";
import { formatNumber, parseNumber } from "./number";

it("reads a comma and a point, and rejects what is not a number", () => {
  expect(["1,5", "1.5", " -0,25 ", "+3", ".5", "2,"].map(parseNumber)).toEqual([
    1.5, 1.5, -0.25, 3, 0.5, 2,
  ]);
  const wrong = ["", "abc", "1,2,3", "1.234,5", "1e3", "Infinity", "--1", "5 m"];
  expect(wrong.map(parseNumber)).toEqual(wrong.map(() => null));
});

it("writes short numbers in each language", () => {
  expect(formatNumber(0.536629832, 3, "es")).toBe("0,537");
  expect(formatNumber(0.536629832, 3, "en")).toBe("0.537");
  expect(formatNumber(-0.5125, 3, "en")).toBe("-0.513");
  expect(formatNumber(1.0005, 3, "en")).toBe("1.001");
  expect(formatNumber(-0.0000001, 3, "en")).toBe("0");
  expect(formatNumber(10000, 1, "es")).toBe("10000");
  expect(formatNumber(1.1 * 100, 1, "en")).toBe("110");
});
