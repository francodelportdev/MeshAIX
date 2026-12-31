import type { RootState } from "@react-three/fiber";
import { FLOOR_SHADOW } from "../viewer/contactShadow";
import { median, summarizeFrames, type FrameStats } from "./frameStats";
import { LEVELS, type BenchmarkLevel } from "./levels";

const WARMUP_MS = 5_000;
const MEASURE_MS = 30_000;
const RUNS_PER_LEVEL = 3;
const SYNCED_FRAMES = 60;

export interface LevelResult extends FrameStats {
  triangles: number;
  isDragging: boolean;
  renderedTriangles: number;
  syncedFrameMs: number;
  savedMs: SavedMs;
  fpsPerRun: number[];
  canvasPixels: string;
  devicePixelRatio: number;
  renderer: string;
  userAgent: string;
  hiddenDuringTest: boolean;
}

function recordFrames(durationMs: number, signal: AbortSignal): Promise<number[]> {
  return new Promise((resolve, reject) => {
    const timestamps: number[] = [];
    function onFrame(time: number) {
      if (signal.aborted) {
        reject(new Error("Benchmark cancelled"));
        return;
      }
      timestamps.push(time);
      if (time - timestamps[0] >= durationMs) {
        resolve(timestamps);
        return;
      }
      requestAnimationFrame(onFrame);
    }
    requestAnimationFrame(onFrame);
  });
}

function measureSyncedFrameMs({ gl, advance }: RootState): number {
  const context = gl.getContext();
  const pixel = new Uint8Array(4);
  const drawFrame = () => {
    advance(performance.now());
    // Reading a pixel blocks until the GPU finishes, which vsync-limited FPS cannot show.
    context.readPixels(0, 0, 1, 1, context.RGBA, context.UNSIGNED_BYTE, pixel);
  };
  // The first frame may compile shaders.
  drawFrame();
  const start = performance.now();
  for (let frame = 0; frame < SYNCED_FRAMES; frame++) drawFrame();
  return (performance.now() - start) / SYNCED_FRAMES;
}

interface SavedMs {
  reflections: number;
  ownShadows: number;
  floorShadow: number;
}

/** How much faster a frame is without each effect. */
function measureSavings(state: RootState, fullMs: number): SavedMs {
  const { scene } = state;
  const { environment } = scene;
  const light = scene.getObjectsByProperty("isDirectionalLight", true)[0];
  const floor = scene.getObjectByName(FLOOR_SHADOW);
  if (!light || !floor) throw new Error("The scene has no lights or floor to measure");

  scene.environment = null;
  const reflections = fullMs - measureSyncedFrameMs(state);
  scene.environment = environment;
  light.castShadow = false;
  const ownShadows = fullMs - measureSyncedFrameMs(state);
  light.castShadow = true;
  floor.visible = false;
  const floorShadow = fullMs - measureSyncedFrameMs(state);
  floor.visible = true;
  return { reflections, ownShadows, floorShadow };
}

function readRendererName({ gl }: RootState): string {
  const context = gl.getContext();
  const info = context.getExtension("WEBGL_debug_renderer_info");
  return String(context.getParameter(info?.UNMASKED_RENDERER_WEBGL ?? context.RENDERER));
}

async function measureLevel(
  level: BenchmarkLevel,
  state: RootState,
  signal: AbortSignal,
): Promise<LevelResult> {
  let hiddenDuringTest = document.hidden;
  const onVisibilityChange = () => {
    hiddenDuringTest ||= document.hidden;
  };
  document.addEventListener("visibilitychange", onVisibilityChange);
  try {
    const runs: FrameStats[] = [];
    for (let run = 0; run < RUNS_PER_LEVEL; run++) {
      await recordFrames(WARMUP_MS, signal);
      runs.push(summarizeFrames(await recordFrames(MEASURE_MS, signal)));
    }
    // Before the next measure, which could change the resolution again.
    const { width, height } = state.gl.domElement;
    const syncedFrameMs = measureSyncedFrameMs(state);
    return {
      triangles: level.triangles,
      isDragging: level.isDragging,
      renderedTriangles: state.gl.info.render.triangles,
      averageFps: median(runs.map((run) => run.averageFps)),
      p95FrameMs: median(runs.map((run) => run.p95FrameMs)),
      slowFramePercent: median(runs.map((run) => run.slowFramePercent)),
      syncedFrameMs,
      savedMs: measureSavings(state, syncedFrameMs),
      fpsPerRun: runs.map((run) => run.averageFps),
      canvasPixels: `${width}x${height}`,
      devicePixelRatio: window.devicePixelRatio,
      renderer: readRendererName(state),
      userAgent: navigator.userAgent,
      hiddenDuringTest,
    };
  } finally {
    document.removeEventListener("visibilitychange", onVisibilityChange);
  }
}

/** Measures every level in order, reporting each one as it starts and finishes. */
export async function runBenchmark(
  state: RootState,
  signal: AbortSignal,
  onLevelStart: (level: BenchmarkLevel) => void,
  onLevelEnd: (result: LevelResult) => void,
): Promise<void> {
  for (const level of LEVELS) {
    onLevelStart(level);
    onLevelEnd(await measureLevel(level, state, signal));
  }
}
