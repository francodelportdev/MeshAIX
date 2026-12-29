import { Euler, MathUtils, Matrix4, Quaternion, Vector3 } from "three";
import { expect, it } from "vitest";
import cases from "../../crates/meshaix-geometry/tests/fixtures/transforms.json";

it.each(cases)("places a point like the engine with rotation $rotation", (example) => {
  const [x, y, z] = example.rotation.map(MathUtils.degToRad);
  const matrix = new Matrix4().compose(
    new Vector3().fromArray(example.position),
    new Quaternion().setFromEuler(new Euler(x, y, z, "XYZ")),
    new Vector3().fromArray(example.scale),
  );
  const point = new Vector3().fromArray(example.point).applyMatrix4(matrix);
  point.toArray().forEach((value, axis) => expect(value).toBeCloseTo(example.expected[axis], 12));
});
