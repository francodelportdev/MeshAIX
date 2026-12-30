import { useMemo } from "react";
import { useToken } from "../theme/useToken";
import { floorGrid, modelCorners } from "./framing";
import type { ScenePart } from "./scene";

/** Draws the floor, with squares that suit the size of the model. */
export function FloorGrid({ parts }: { parts: ScenePart[] }) {
  const color = useToken("--grid");
  const corners = useMemo(() => modelCorners(parts), [parts]);
  if (corners.length === 0) return null;
  const { step, cells, center } = floorGrid(corners);
  return (
    <gridHelper
      args={[step * cells, cells, color, color]}
      position={center}
      raycast={() => null}
      material-toneMapped={false}
    />
  );
}
