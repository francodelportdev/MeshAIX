import { useMemo } from "react";
import type { BufferGeometry } from "three";
import { reflectNearLights } from "./nearStudio";

/** How the surface of a part looks. Goes inside its mesh. */
export function PartMaterial({
  geometry,
  ...values
}: {
  /** The one of the mesh. */
  geometry: BufferGeometry;
  color: string;
  metalness: number;
  roughness: number;
}) {
  const prepareShader = useMemo(() => reflectNearLights(geometry), [geometry]);
  // The size of the part is read only when its material is new.
  return <meshStandardMaterial key={geometry.uuid} {...values} onBeforeCompile={prepareShader} />;
}
