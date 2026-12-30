import { CanvasTexture, RepeatWrapping, SRGBColorSpace } from "three";

const CELLS = 10;
const CELL_PIXELS = 128;

function drawCell(context: CanvasRenderingContext2D, column: number, row: number) {
  const left = column * CELL_PIXELS;
  const top = (CELLS - 1 - row) * CELL_PIXELS;
  const middle = left + CELL_PIXELS / 2;
  context.fillStyle = (column + row) % 2 ? "#ffffff" : "#c4c4c4";
  context.fillRect(left, top, CELL_PIXELS, CELL_PIXELS);
  context.fillStyle = "#1c1c1c";
  context.fillText(String(row * CELLS + column), middle, top + CELL_PIXELS * 0.62);
  // Numbers such as 88 look the same upside down.
  context.beginPath();
  context.moveTo(middle, top + 12);
  context.lineTo(middle - 12, top + 30);
  context.lineTo(middle + 12, top + 30);
  context.fill();
}

/**
 * Draws one meter of texture with cells of 10 cm, to check sizes, turns and mirrored faces.
 *
 * Numbers grow by 1 to the right and by 10 upwards. A thick line marks each meter.
 */
export function createTestGrid(): CanvasTexture {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = CELLS * CELL_PIXELS;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("could not draw the test grid: no 2D canvas");
  context.font = `bold ${CELL_PIXELS / 2}px sans-serif`;
  context.textAlign = "center";
  context.textBaseline = "middle";
  for (let row = 0; row < CELLS; row++) {
    for (let column = 0; column < CELLS; column++) drawCell(context, column, row);
  }
  context.strokeStyle = "#e0245e";
  context.lineWidth = 12;
  context.strokeRect(0, 0, canvas.width, canvas.height);

  const texture = new CanvasTexture(canvas);
  texture.wrapS = texture.wrapT = RepeatWrapping;
  texture.colorSpace = SRGBColorSpace;
  texture.anisotropy = 8;
  return texture;
}
