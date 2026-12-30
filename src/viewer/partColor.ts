const COLORS = ["#d9a441", "#4f9d8f", "#c8553d", "#5b7db1", "#9b6fae", "#8a9a5b"];

/** Tells the parts apart until they have materials. */
export function partColor(index: number): string {
  return COLORS[index % COLORS.length];
}
