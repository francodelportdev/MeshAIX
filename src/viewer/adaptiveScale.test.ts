import { describe, expect, it } from "vitest";
import { createAdaptiveScale, type AdaptiveScale } from "./adaptiveScale";

const LOWEST = 0.5;

/** Moves for some frames, and gives the scale of each one. */
function move(
  control: AdaptiveScale,
  frames: number,
  duration: (scale: number, frame: number) => number,
  start = 0,
): { scales: number[]; end: number } {
  let now = start;
  let scale = 1;
  const scales = Array.from({ length: frames }, (_, frame) => {
    now += duration(scale, frame);
    scale = control.nextFrame(now, true, LOWEST).scale;
    return scale;
  });
  return { scales, end: now };
}

describe("adaptive scale", () => {
  it("never starts on a machine that reaches the goal", () => {
    // Two rough patches of 40 frames in each 200, for an average of 52 FPS.
    const uneven = (_: number, frame: number) => (frame % 100 < 40 && frame % 2 === 0 ? 33 : 17);
    const { scales } = move(createAdaptiveScale(), 5000, uneven);
    expect(new Set(scales)).toEqual(new Set([1]));
  });

  it("ignores a hiccup of the system", () => {
    const hiccup = (_: number, frame: number) => (frame % 50 < 2 ? 400 : 17);
    const { scales } = move(createAdaptiveScale(), 1000, hiccup);
    expect(Math.min(...scales)).toBe(1);
  });

  it("goes down in small steps until moving is smooth", () => {
    const { scales } = move(createAdaptiveScale(), 200, (scale) => 30 * scale ** 2);
    const steps = scales.slice(1).map((scale, index) => scale / scales[index]);
    expect(Math.min(...steps)).toBeGreaterThan(0.89);
    expect(Math.max(...steps)).toBe(1);
    expect(30 * scales[199] ** 2).toBeLessThanOrEqual(20);
    expect(scales[199]).toBeGreaterThan(LOWEST);
  });

  it("goes back to the full resolution in steps when the view is still, and then rests", () => {
    const control = createAdaptiveScale();
    const { end } = move(control, 600, (scale) => 60 * scale ** 2);
    let now = end + 250;
    let plan = control.nextFrame(now, false, LOWEST);
    let previous = plan.scale;
    expect(previous).toBeLessThan(0.7);
    while (plan.needsAnother) {
      now += 16;
      plan = control.nextFrame(now, false, LOWEST);
      expect(plan.scale / previous).toBeLessThan(1.12);
      previous = plan.scale;
    }
    expect(plan.scale).toBe(1);
  });

  it("recovers while moving once the machine is free again", () => {
    const control = createAdaptiveScale();
    const busy = move(control, 6000, (scale) => 45 * scale ** 2);
    expect(Math.min(...busy.scales.slice(-1000))).toBeLessThan(0.7);
    const free = move(control, 1500, () => 17, busy.end);
    expect(free.scales[1499]).toBe(1);
  });

  it("tries more pixels less and less often while the machine stays slow", () => {
    const { scales } = move(createAdaptiveScale(), 12000, (scale) =>
      Math.max(16.7, 45 * scale ** 2),
    );
    const triesIn = (part: number[]) =>
      part.filter((scale, index) => index > 0 && scale > part[index - 1]).length;
    expect(triesIn(scales.slice(0, 1000))).toBeGreaterThan(1);
    expect(triesIn(scales.slice(2000))).toBeLessThanOrEqual(11);
  });

  it("keeps drawing during a short pause, to measure the machine and not the hand", () => {
    const control = createAdaptiveScale();
    control.nextFrame(0, true, LOWEST);
    expect(control.nextFrame(100, false, LOWEST).needsAnother).toBe(true);
    expect(control.nextFrame(250, false, LOWEST)).toEqual({ scale: 1, needsAnother: false });
  });

  it("does not give up when another program gets heavier on the way down", () => {
    const heavier = (scale: number, frame: number) => (frame < 100 ? 30 : 50) * (0.4 + scale ** 2);
    const { scales } = move(createAdaptiveScale(), 3000, heavier);
    expect(new Set(scales.slice(1000))).toEqual(new Set([LOWEST]));
  });

  it("gives up when fewer pixels do not help, as on a screen of 30 Hz", () => {
    const { scales } = move(createAdaptiveScale(), 2000, () => 33);
    expect(Math.min(...scales)).toBe(LOWEST);
    expect(scales[1999]).toBe(1);
  });
});
