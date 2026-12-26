export const PART_COUNT = 50;

export interface BenchmarkLevel {
  triangles: number;
  tubularSegments: number;
  radialSegments: number;
}

function createLevel(tubularSegments: number, radialSegments: number): BenchmarkLevel {
  return {
    triangles: PART_COUNT * tubularSegments * radialSegments * 2,
    tubularSegments,
    radialSegments,
  };
}

export const LEVELS: BenchmarkLevel[] = [
  createLevel(20, 5),
  createLevel(100, 10),
  createLevel(250, 20),
];
