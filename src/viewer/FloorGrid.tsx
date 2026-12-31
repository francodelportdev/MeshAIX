import type { Vector3 } from "three";
import { useToken } from "../theme/useToken";
import { floorGrid } from "./framing";

/** Draws the floor, with squares that suit the size of the model. */
export function FloorGrid({ corners }: { corners: Vector3[] }) {
  const color = useToken("--grid");
  const { step, cells, center } = floorGrid(corners);
  return (
    <gridHelper
      args={[step * cells, cells, color, color]}
      position={center}
      raycast={() => null}
      material-toneMapped={false}
      material-depthWrite={false}
    />
  );
}
