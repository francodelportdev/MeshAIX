import { BoxGeometry, PerspectiveCamera, Vector3 } from "three";
import { describe, expect, it } from "vitest";
import { fitDistance, floorGrid, modelCorners, sphereAround, viewCorners } from "./framing";
import type { ScenePart } from "./scene";

function boxPart(size: [number, number, number], position: [number, number, number]): ScenePart {
  return {
    id: "part_1",
    name: "Box",
    alias: "box",
    size,
    pose: { position, rotation: [0, 0, 0], scale: 1 },
    bottom: 0,
    ownRotation: [0, 0, 0],
    ownScale: 1,
    follows: null,
    isAdjusted: false,
    material: { color: "#cccccc", metallic: 0, roughness: 0.5 },
    isVisible: true,
    mirror: [],
    meshId: 1,
    geometry: new BoxGeometry(...size),
  };
}

const MODELS = {
  sword: boxPart([0.1, 0.03, 1.2], [0, 0, 0.6]),
  house: boxPart([12, 9, 7], [40, 0, 3.5]),
  coin: boxPart([0.02, 0.02, 0.002], [0, 0, 0.001]),
};

describe("framing", () => {
  it("fits every corner in the sphere the shadows cover", () => {
    const corners = modelCorners(Object.values(MODELS));
    const { center, radius } = sphereAround(corners);
    const farthest = Math.max(...corners.map((corner) => corner.distanceTo(center)));
    expect(radius).toBeCloseTo(farthest);
  });

  it("turns the model so Z looks up", () => {
    const heights = modelCorners([MODELS.sword]).map(({ y }) => y);
    expect(Math.min(...heights)).toBeCloseTo(0);
    expect(Math.max(...heights)).toBeCloseTo(1.2);
  });

  it.each(Object.entries(MODELS))("fits a %s inside the view, touching its limit", (_, part) => {
    const corners = modelCorners([part]);
    const camera = new PerspectiveCamera(50, 1.5, 0.0001, 1000);
    const vertical = Math.tan((25 * Math.PI) / 180);
    const center = new Vector3(part.pose.position[0], part.pose.position[2], 0);
    const direction = new Vector3(0.6, 0.5, 1).normalize();
    camera.position.copy(center).add(direction);
    camera.lookAt(center);
    const lens = { horizontal: vertical * 1.5, vertical };
    const distance = fitDistance(corners, center, camera.quaternion, lens);
    camera.position.copy(center).addScaledVector(direction, distance);
    camera.updateMatrixWorld();
    const reach = corners.map((corner) => {
      const { x, y } = corner.project(camera);
      return Math.max(Math.abs(x), Math.abs(y));
    });
    expect(Math.max(...reach)).toBeCloseTo(1);
  });

  it("leaves room for a model of one meter in an empty project", () => {
    const { step, center } = floorGrid(viewCorners([]));
    expect(step).toBeCloseTo(0.1);
    expect(center.toArray()).toEqual([0, 0, 0]);
    expect(viewCorners([MODELS.house])).toEqual(modelCorners([MODELS.house]));
  });

  it("draws squares that suit the size of the model", () => {
    expect(floorGrid(modelCorners([MODELS.sword])).step).toBeCloseTo(0.1);
    expect(floorGrid(modelCorners([MODELS.house])).step).toBe(1);
    expect(floorGrid(modelCorners([MODELS.house])).center.toArray()).toEqual([40, 0, 0]);
  });
});
