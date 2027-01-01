import { Box3, Euler, MathUtils, Matrix4, Quaternion, Sphere, Vector3 } from "three";
import { meshScale, type ScenePart } from "./scene";

/** Turns the model, which has Z up, to the axes of Three.js, which have Y up. */
export const Z_UP_TO_Y_UP: [x: number, y: number, z: number] = [-Math.PI / 2, 0, 0];

/** The same turn as a matrix. */
export const TO_VIEW = new Matrix4().makeRotationFromEuler(new Euler(...Z_UP_TO_Y_UP));

/** What the camera sees: half of its angles, as tangents. */
export interface Lens {
  horizontal: number;
  vertical: number;
}

/** Where the mesh of a part goes, in the axes of the view. */
export function partMatrix({ pose, mirror }: ScenePart): Matrix4 {
  const [x, y, z] = pose.rotation.map(MathUtils.degToRad);
  return new Matrix4()
    .compose(
      new Vector3(...pose.position),
      new Quaternion().setFromEuler(new Euler(x, y, z)),
      new Vector3(...meshScale(pose.scale, mirror)),
    )
    .premultiply(TO_VIEW);
}

function partCorners(part: ScenePart): Vector3[] {
  const { geometry } = part;
  if (!geometry.boundingBox) geometry.computeBoundingBox();
  const box = geometry.boundingBox;
  if (!box || box.isEmpty()) return [];
  const toView = partMatrix(part);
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

/** What an empty project shows: the space of a model of one meter, on the floor. */
const EMPTY_SPACE = [new Vector3(-0.5, 0, -0.5), new Vector3(0.5, 1, 0.5)];

/** The corners of what the view shows: the model, or the space for one. */
export function viewCorners(parts: ScenePart[]): Vector3[] {
  const corners = modelCorners(parts);
  return corners.length > 0 ? corners : EMPTY_SPACE;
}

/** The sphere around some corners, with its center in the middle of their box. */
export function sphereAround(corners: Vector3[]): Sphere {
  const center = new Box3().setFromPoints(corners).getCenter(new Vector3());
  return new Sphere(center, Math.max(...corners.map((corner) => corner.distanceTo(center))));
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
