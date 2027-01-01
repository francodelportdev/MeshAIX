/** The goal of the viewer, 50 FPS. Once it starts, it goes down until reaching it. */
const GOAL_FRAME_MS = 20;
/** It takes a bit more than the goal to start, so a machine around it is left alone. */
const START_FRAME_MS = 22;
const WINDOW_FRAMES = 20;
/** Left out of each window, so a single hiccup of the system does not count. */
const HICCUPS = 2;
/** How many slow windows in a row it takes to start. */
const WINDOWS_TO_START = 3;
const STEP = 0.9;
/** After this long without moving, the view is still. */
const STILL_AFTER_MS = 250;
/** With less difference than this, the resolution does not change the speed. */
const USEFUL_GAIN = 0.9;
/** How many smooth windows to wait before trying more pixels. About 2 s at 60 FPS. */
const SHORTEST_WAIT = 6;
/** Each failed try doubles the wait up to this, so a slow machine does not keep changing. */
const LONGEST_WAIT = 48;

/** Decides how much of the full resolution to draw with. */
export interface AdaptiveScale {
  /** Takes the time of each frame before it is drawn, in milliseconds. */
  nextFrame: (now: number, hasMoved: boolean, lowest: number) => FramePlan;
}

export interface FramePlan {
  /** From the lowest to 1, the full resolution. */
  scale: number;
  /** Tells whether to draw another frame, even if nothing changes. */
  needsAnother: boolean;
}

function typicalDuration(durations: number[]): number {
  const kept = [...durations].sort((a, b) => a - b).slice(0, -HICCUPS);
  return kept.reduce((sum, duration) => sum + duration, 0) / kept.length;
}

/**
 * Lowers the resolution little by little while moving is slow, and brings it back when still.
 *
 * While moving, it tries from time to time whether the machine can draw more pixels again.
 */
export function createAdaptiveScale(): AdaptiveScale {
  let scale = 1;
  let lastMove = -Infinity;
  let previous: number | null = null;
  let durations: number[] = [];
  let slowWindows = 0;
  let smoothWindows = 0;
  let wait = SHORTEST_WAIT;
  let isTrying = false;
  let fullDuration = 0;
  let lowestDuration = 0;
  let isUseless = false;
  let isProven = false;

  const raise = () => {
    scale = Math.min(1, scale / STEP);
  };

  /** The screen limits the speed, so only drawing more pixels tells whether there is room. */
  const tryMore = () => {
    if (isTrying) wait = SHORTEST_WAIT;
    smoothWindows += 1;
    if (scale === 1) isTrying = false;
    if (scale === 1 || (!isTrying && smoothWindows < wait)) return;
    isTrying = true;
    smoothWindows = 0;
    raise();
  };

  const judgeWindow = (duration: number, lowest: number) => {
    if (isUseless) {
      // Another program can get heavier on the way down and hide the gain.
      isProven = scale > lowest && lowestDuration < duration * USEFUL_GAIN;
      isUseless = !isProven;
      if (isUseless) raise();
      return;
    }
    if (duration <= (scale === 1 ? START_FRAME_MS : GOAL_FRAME_MS)) {
      slowWindows = 0;
      tryMore();
      return;
    }
    slowWindows += 1;
    smoothWindows = 0;
    if (scale === 1) {
      if (slowWindows < WINDOWS_TO_START) return;
      fullDuration = duration;
    }
    if (isTrying) {
      isTrying = false;
      wait = Math.min(LONGEST_WAIT, wait * 2);
    }
    if (scale <= lowest) {
      lowestDuration = duration;
      isUseless = !isProven && duration > fullDuration * USEFUL_GAIN;
      return;
    }
    scale = Math.max(lowest, scale * STEP);
  };

  return {
    nextFrame: (now, hasMoved, lowest) => {
      if (hasMoved) lastMove = now;
      if (now - lastMove >= STILL_AFTER_MS) {
        previous = null;
        durations = [];
        slowWindows = 0;
        smoothWindows = 0;
        wait = SHORTEST_WAIT;
        isTrying = false;
        raise();
        return { scale, needsAnother: scale < 1 };
      }
      if (previous !== null) durations.push(now - previous);
      previous = now;
      if (durations.length === WINDOW_FRAMES) {
        judgeWindow(typicalDuration(durations), lowest);
        durations = [];
      }
      // The view draws on demand, so a slow hand on the mouse would look like a slow machine.
      return { scale, needsAnother: true };
    },
  };
}
