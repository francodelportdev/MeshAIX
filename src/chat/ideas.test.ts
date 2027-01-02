import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { IDEAS } from "./ideas";

describe("ideas", () => {
  it("are requests of the specification, in both languages", () => {
    const spec = readFileSync("SPEC.md", "utf8");
    IDEAS.es.forEach((idea, index) => expect(spec).toContain(`- "${idea}" / "${IDEAS.en[index]}"`));
    expect(IDEAS.en).toHaveLength(IDEAS.es.length);
  });
});
