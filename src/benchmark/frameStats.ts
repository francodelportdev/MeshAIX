const SLOW_FRAME_MS = 33;

export interface FrameStats {
  averageFps: number;
  p95FrameMs: number;
  slowFramePercent: number;
}

/** Summarizes consecutive frame timestamps, in milliseconds. */
export function summarizeFrames(timestamps: number[]): FrameStats {
  if (timestamps.length < 2) {
    throw new Error("At least two frames are needed to measure frame time");
  }
  const durations = timestamps.slice(1).map((time, i) => time - timestamps[i]);
  const totalMs = timestamps[timestamps.length - 1] - timestamps[0];
  const sorted = [...durations].sort((a, b) => a - b);
  const slowFrames = durations.filter((ms) => ms > SLOW_FRAME_MS).length;
  return {
    averageFps: (durations.length * 1000) / totalMs,
    p95FrameMs: sorted[Math.ceil(sorted.length * 0.95) - 1],
    slowFramePercent: (slowFrames * 100) / durations.length,
  };
}

/** Returns the middle value of an odd-length list. */
export function median(values: number[]): number {
  return [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
}
