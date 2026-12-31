import type { BufferGeometry } from "three";
import { decodeMaix } from "./maix";
import { createMeshGeometry } from "./meshGeometry";

export type Vector = [x: number, y: number, z: number];
export type Axis = "x" | "y" | "z";

/** Where a part is in the model, with everything its bases do to it. */
export interface Pose {
  position: Vector;
  /** Degrees around each axis, as `THREE.Euler` with order `XYZ`. */
  rotation: Vector;
  scale: number;
}

/** How the surface of a part looks, without its textures. */
export interface Material {
  /** As `#rrggbb`. */
  color: string;
  /** From 0 to 1, like the roughness. */
  metallic: number;
  roughness: number;
}

/** How much space something takes in the model, in meters. */
export interface Extent {
  size: Vector;
  bounds: { min: Vector; max: Vector };
}

/** A possible mistake in the model, which does not block a change. */
export interface Warning {
  type: "floating" | "overlap" | "incomplete";
  part_ids: string[];
  message: string;
}

/** What a request changed in the model. */
export interface ChangedParts {
  parts: PartSummary[];
  /** The IDs of all the parts in the model. The ones that are not here were deleted. */
  order: string[];
  /** Parts that follow one with a new size and kept their own, so they may not fit. */
  followers: Follower[];
  model: Extent;
  /** Up to 10, with the parts that changed first. */
  warnings: Warning[];
  /** How many more there are. */
  warnings_left_out: number;
}

/** A part to review because the one it follows has another size. */
export interface Follower {
  part_id: string;
  alias: string;
  /** The alias of the part it is placed on. */
  follows: string;
  size: Vector;
}

/** A part named in a response. */
export interface PartSummary extends Extent {
  part_id: string;
  /** The visible name. */
  name: string;
  alias: string;
  pose: Pose;
  /** Degrees around each axis, without the turn of the part it follows. */
  own_rotation: Vector;
  /** 1 is the size of the recipe, without the scale of the part it follows. */
  own_scale: number;
  /** The ID of the part it is placed on. */
  follows: string | null;
  /** Tells whether it was moved, turned or scaled by hand. */
  is_adjusted: boolean;
  material: Material;
  visible: boolean;
  /** The axes along which the mesh is reflected. */
  mirror: Axis[];
  /** The same for a part and its copies. */
  mesh_id: number;
  /** Tells whether the part has another mesh than before. */
  mesh_changed: boolean;
}

export interface ScenePart {
  id: string;
  name: string;
  alias: string;
  size: Vector;
  /** Its lowest point in the model, in meters. */
  bottom: number;
  pose: Pose;
  ownRotation: Vector;
  ownScale: number;
  follows: string | null;
  isAdjusted: boolean;
  material: Material;
  isVisible: boolean;
  mirror: Axis[];
  meshId: number;
  /** Shared by the parts with the same mesh. */
  geometry: BufferGeometry;
}

/** Where a part would be after a change that was not made. */
export interface PartPose {
  part_id: string;
  pose: Pose;
}

/** A part that changed. */
export interface PartUpdate extends Omit<ScenePart, "geometry"> {
  /** Missing if a later request already replaced the mesh. Its response brings the new one. */
  geometry: BufferGeometry | null;
  /** Tells whether the mesh did not have to be sent for this part. */
  isReused: boolean;
}

/** Gives each part its mesh, asking the engine only once for each one not on screen. */
export async function loadUpdates(
  parts: PartSummary[],
  current: ScenePart[],
  fetchMesh: (meshId: number) => Promise<ArrayBuffer>,
): Promise<PartUpdate[]> {
  const onScreen = new Map(current.map((part) => [part.meshId, part.geometry]));
  const missing = new Set(parts.map((part) => part.mesh_id).filter((id) => !onScreen.has(id)));
  const loaded = new Map(
    await Promise.all(
      [...missing].map(async (id) => {
        const bytes = await fetchMesh(id);
        const geometry = bytes.byteLength > 0 ? createMeshGeometry(decodeMaix(bytes)) : null;
        return [id, geometry] as const;
      }),
    ),
  );
  const firstWithMesh = new Map(
    parts.map((part) => [part.mesh_id, part.part_id] as const).reverse(),
  );
  return parts.map(({ part_id, visible, mesh_id, ...part }) => ({
    id: part_id,
    name: part.name,
    alias: part.alias,
    size: part.size,
    bottom: part.bounds.min[2],
    pose: part.pose,
    ownRotation: part.own_rotation,
    ownScale: part.own_scale,
    follows: part.follows,
    isAdjusted: part.is_adjusted,
    material: part.material,
    isVisible: visible,
    mirror: part.mirror,
    meshId: mesh_id,
    geometry: onScreen.get(mesh_id) ?? loaded.get(mesh_id) ?? null,
    isReused: onScreen.has(mesh_id) || firstWithMesh.get(mesh_id) !== part_id,
  }));
}

/** Updates the parts that changed, and leaves the list as `order`, without the deleted ones. */
export function mergeParts(
  current: ScenePart[],
  updates: PartUpdate[],
  order: string[],
): ScenePart[] {
  const known = new Map(current.map((part) => [part.id, part]));
  for (const update of updates) {
    const { geometry } = update;
    if (geometry) known.set(update.id, { ...update, geometry });
  }
  return order.flatMap((id) => known.get(id) ?? []);
}

/** Scales a mesh by the pose, and reflects it along the axes of `mirror`. */
export function meshScale(scale: number, mirror: Axis[]): Vector {
  const along = (axis: Axis) => (mirror.includes(axis) ? -scale : scale);
  return [along("x"), along("y"), along("z")];
}

/** How many times the texture repeats, reflected again so it does not read mirrored. */
export function textureRepeat(scale: number, mirror: Axis[]): [u: number, v: number] {
  const isTurnedAround = mirror.includes("x") !== mirror.includes("y");
  return [isTurnedAround ? -scale : scale, mirror.includes("z") ? -scale : scale];
}

/** How many triangles the mesh of a part has. */
export function triangleCount({ geometry }: ScenePart): number {
  return (geometry.index?.count ?? 0) / 3;
}
