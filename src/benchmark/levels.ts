export const PART_COUNT = 50;

export interface BenchmarkLevel {
  triangles: number;
  tubularSegments: number;
  radialSegments: number;
  /** Moves a part in every frame, so the shadows are drawn again. */
  isDragging: boolean;
}

function createLevel(
  tubularSegments: number,
  radialSegments: number,
  isDragging = false,
): BenchmarkLevel {
  return {
    triangles: PART_COUNT * tubularSegments * radialSegments * 2,
    tubularSegments,
    radialSegments,
    isDragging,
  };
}

export const LEVELS: BenchmarkLevel[] = [
  createLevel(20, 5),
  createLevel(100, 10),
  createLevel(100, 10, true),
  createLevel(250, 20),
];
