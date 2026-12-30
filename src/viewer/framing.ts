import { Box3, Euler, MathUtils, Matrix4, Quaternion, Vector3 } from "three";
import { meshScale, type ScenePart } from "./scene";

/** Turns the model, which has Z up, to the axes of Three.js, which have Y up. */
export const Z_UP_TO_Y_UP: [x: number, y: number, z: number] = [-Math.PI / 2, 0, 0];

const TO_VIEW = new Matrix4().makeRotationFromEuler(new Euler(...Z_UP_TO_Y_UP));

/** What the camera sees: half of its angles, as tangents. */
export interface Lens {
  horizontal: number;
  vertical: number;
}

function partCorners({ geometry, pose, mirror }: ScenePart): Vector3[] {
  if (!geometry.boundingBox) geometry.computeBoundingBox();
  const box = geometry.boundingBox;
  if (!box || box.isEmpty()) return [];
  const [x, y, z] = pose.rotation.map(MathUtils.degToRad);
  const toView = new Matrix4()
    .compose(
      new Vector3(...pose.position),
      new Quaternion().setFromEuler(new Euler(x, y, z)),
      new Vector3(...meshScale(pose.scale, mirror)),
    )
    .premultiply(TO_VIEW);
  return [box.min.x, box.max.x].flatMap((cornerX) =>
    [box.min.y, box.max.y].flatMap((cornerY) =>
      [box.min.z, box.max.z].map((cornerZ) =>
        new Vector3(cornerX, cornerY, cornerZ).applyMatrix4(toView),
      ),
    ),
  );
}

/** The corners of the boxes around each part, in the axes of the view. */
export function modelCorners(parts: ScenePart[]): Vector3[] {
  return parts.flatMap(partCorners);
}

/** How far from the center the camera has to be to see every corner. */
export function fitDistance(
  corners: Vector3[],
  center: Vector3,
  orientation: Quaternion,
  lens: Lens,
): number {
  const toCamera = orientation.clone().invert();
  const distances = corners.map((corner) => {
    const { x, y, z } = corner.clone().sub(center).applyQuaternion(toCamera);
    return z + Math.max(Math.abs(x) / lens.horizontal, Math.abs(y) / lens.vertical);
  });
  return Math.max(...distances);
}

/** The floor grid that suits a model: whole steps of 1 cm, 10 cm, 1 m… */
export function floorGrid(corners: Vector3[]): { step: number; cells: number; center: Vector3 } {
  const box = new Box3().setFromPoints(corners);
  const size = box.getSize(new Vector3()).length();
  const step = 10 ** Math.round(Math.log10(size / 8));
  const center = box.getCenter(new Vector3()).divideScalar(step).round().multiplyScalar(step);
  return { step, cells: 2 * Math.ceil((2 * size) / step), center: center.setY(0) };
}
