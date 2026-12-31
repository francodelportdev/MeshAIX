import { useMemo } from "react";
import { FloorGrid } from "./FloorGrid";
import { FloorShadow } from "./FloorShadow";
import { modelCorners, partMatrix, sphereAround } from "./framing";
import type { ScenePart } from "./scene";
import { StudioLight } from "./StudioLight";

/** The lights and the floor around the model, which suit its size. */
export function ModelStage({ parts }: { parts: ScenePart[] }) {
  const stage = useMemo(() => {
    const corners = modelCorners(parts);
    if (corners.length === 0) return null;
    const casters = parts.map((part) => ({ geometry: part.geometry, matrix: partMatrix(part) }));
    return { corners, casters, bounds: sphereAround(corners) };
  }, [parts]);
  if (!stage) return null;
  const { corners, casters, bounds } = stage;
  return (
    <>
      <StudioLight bounds={bounds} model={parts} />
      <FloorGrid corners={corners} />
      <FloorShadow bounds={bounds} casters={casters} />
    </>
  );
}
