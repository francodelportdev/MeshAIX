import { useMemo } from "react";
import { FloorGrid } from "./FloorGrid";
import { FloorShadow } from "./FloorShadow";
import { partMatrix, sphereAround, viewCorners } from "./framing";
import type { ScenePart } from "./scene";
import { StudioLight } from "./StudioLight";

/** The lights and the floor around the model. Hiding a part does not move them. */
export function ModelStage({ parts }: { parts: ScenePart[] }) {
  const { corners, casters, bounds } = useMemo(() => {
    const corners = viewCorners(parts);
    const visible = parts.filter((part) => part.isVisible);
    const casters = visible.map((part) => ({ geometry: part.geometry, matrix: partMatrix(part) }));
    return { corners, casters, bounds: sphereAround(corners) };
  }, [parts]);
  return (
    <>
      {parts.length > 0 && <StudioLight bounds={bounds} model={parts} />}
      <FloorGrid corners={corners} />
      {parts.length > 0 && <FloorShadow bounds={bounds} casters={casters} />}
    </>
  );
}
