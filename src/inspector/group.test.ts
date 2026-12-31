import { expect, it } from "vitest";
import type { ScenePart } from "../viewer/scene";
import { isGroupOnFloor } from "./group";

const part = (id: string, follows: string | null, bottom: number) =>
  ({ id, follows, bottom }) as ScenePart;

it("looks at the lowest point of the whole group, whatever part is selected", () => {
  const [top, leg, stretcher] = [
    part("top", null, 0.7),
    part("leg", "top", 0),
    part("bar", "leg", 0.1),
  ];
  const sword = part("sword", null, 0.3);
  const parts = [top, leg, stretcher, sword];
  expect(parts.map((selected) => isGroupOnFloor(selected, parts))).toEqual([
    true,
    true,
    true,
    false,
  ]);
  // While a change is tried, the selected part is a copy of the one in the list.
  expect(isGroupOnFloor({ ...top }, parts)).toBe(true);
  expect(isGroupOnFloor(top, [top, part("leg", "top", -0.35), stretcher])).toBe(false);
});
