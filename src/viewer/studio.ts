import {
  BackSide,
  BoxGeometry,
  Color,
  Mesh,
  MeshBasicMaterial,
  PlaneGeometry,
  PMREMGenerator,
  Scene,
  type Texture,
  type WebGLRenderer,
} from "three";

/** A white panel of light that looks at the center, where the model is. */
interface Panel {
  position: [x: number, y: number, z: number];
  size: [width: number, height: number];
  brightness: number;
}

const ROOM_SIZE = 20;
const WALL_BRIGHTNESS = 0.42;
const FLOOR_BRIGHTNESS = 0.3;
const REFLECTION_BLUR = 0.015;

/** Around the model, so every side has something with a shape to reflect. */
const PANELS: Panel[] = [
  { position: [0, 9, 1], size: [9, 7], brightness: 3 },
  { position: [-8, 3.5, 5], size: [3.5, 8], brightness: 4 },
  { position: [8, 3, 4], size: [2, 8], brightness: 2.5 },
  { position: [6, 4, -8], size: [4, 7], brightness: 2.5 },
  { position: [-6, 3, -8], size: [2, 7], brightness: 2 },
];

function gray(brightness: number): MeshBasicMaterial {
  return new MeshBasicMaterial({ color: new Color().setScalar(brightness) });
}

function createRoom(): Scene {
  const room = new Scene();
  const wall = gray(WALL_BRIGHTNESS);
  const floor = gray(FLOOR_BRIGHTNESS);
  const sides = [wall, wall, wall, floor, wall, wall];
  sides.forEach((side) => (side.side = BackSide));
  room.add(new Mesh(new BoxGeometry(ROOM_SIZE, ROOM_SIZE, ROOM_SIZE), sides));
  for (const { position, size, brightness } of PANELS) {
    const panel = new Mesh(new PlaneGeometry(...size), gray(brightness));
    panel.position.set(...position);
    panel.lookAt(0, 0, 0);
    room.add(panel);
  }
  return room;
}

/** Draws a photo studio, all in grays, to light the model and be reflected in it. */
export function createStudio(renderer: WebGLRenderer): Texture {
  const generator = new PMREMGenerator(renderer);
  const room = createRoom();
  const { texture } = generator.fromScene(room, REFLECTION_BLUR);
  generator.dispose();
  room.traverse((object) => {
    if (!(object instanceof Mesh)) return;
    const { geometry, material } = object as Mesh;
    geometry.dispose();
    [material].flat().forEach((side) => side.dispose());
  });
  return texture;
}
