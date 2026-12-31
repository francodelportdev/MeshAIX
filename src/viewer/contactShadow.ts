import {
  CustomBlending,
  DoubleSide,
  HalfFloatType,
  MaxEquation,
  Mesh,
  OneFactor,
  OrthographicCamera,
  PlaneGeometry,
  Scene,
  ShaderMaterial,
  Vector2,
  WebGLRenderTarget,
  type BufferGeometry,
  type Matrix4,
  type Texture,
  type Vector3,
  type WebGLRenderer,
} from "three";

/** The name of its mesh in the scene. */
export const FLOOR_SHADOW = "floor-shadow";

const PIXELS = 512;
const BLUR_PASSES = [3.5, 1.5];

const HEIGHT_VERTEX = /* glsl */ `
  varying float height;

  void main() {
    vec4 world = modelMatrix * vec4(position, 1.0);
    height = world.y;
    gl_Position = projectionMatrix * viewMatrix * world;
  }
`;

const HEIGHT_FRAGMENT = /* glsl */ `
  uniform float reach;
  varying float height;

  void main() {
    float closeness = clamp(1.0 - height / reach, 0.0, 1.0);
    gl_FragColor = vec4(closeness * closeness);
  }
`;

const SCREEN_VERTEX = /* glsl */ `
  varying vec2 spot;

  void main() {
    spot = uv;
    gl_Position = vec4(position.xy * 2.0, 0.0, 1.0);
  }
`;

const BLUR_FRAGMENT = /* glsl */ `
  uniform sampler2D image;
  uniform vec2 stride;
  varying vec2 spot;

  void main() {
    float sum = 0.0;
    float total = 0.0;
    for (int index = -6; index <= 6; index++) {
      float weight = exp(-float(index * index) / 12.0);
      sum += texture2D(image, spot + stride * float(index)).r * weight;
      total += weight;
    }
    gl_FragColor = vec4(sum / total);
  }
`;

/** A mesh that shades the floor. */
export interface Caster {
  geometry: BufferGeometry;
  /** Its place in the axes of the view. */
  matrix: Matrix4;
}

/** Draws how close the model is to each point of the floor, seen from below and blurred. */
export interface ContactShadow {
  texture: Texture;
  /** `size` is the side of the square of floor around `center`. */
  draw: (casters: Caster[], center: Vector3, size: number, reach: number) => void;
  dispose: () => void;
}

/** Prepares the soft shadow where the model touches the floor. */
export function createContactShadow(renderer: WebGLRenderer): ContactShadow {
  const createTarget = () => new WebGLRenderTarget(PIXELS, PIXELS, { type: HalfFloatType });
  const image = createTarget();
  const spare = createTarget();
  const heightMaterial = new ShaderMaterial({
    vertexShader: HEIGHT_VERTEX,
    fragmentShader: HEIGHT_FRAGMENT,
    uniforms: { reach: { value: 1 } },
    side: DoubleSide,
    // Keeps the closest part whatever the order they are drawn in.
    depthTest: false,
    blending: CustomBlending,
    blendEquation: MaxEquation,
    blendSrc: OneFactor,
    blendDst: OneFactor,
  });
  const blurMaterial = new ShaderMaterial({
    vertexShader: SCREEN_VERTEX,
    fragmentShader: BLUR_FRAGMENT,
    uniforms: { image: { value: null }, stride: { value: new Vector2() } },
    depthTest: false,
  });
  const camera = new OrthographicCamera();
  const screen = new Mesh(new PlaneGeometry(1, 1), blurMaterial);
  screen.frustumCulled = false;

  const blur = (from: WebGLRenderTarget, to: WebGLRenderTarget, x: number, y: number) => {
    blurMaterial.uniforms.image.value = from.texture;
    (blurMaterial.uniforms.stride.value as Vector2).set(x / PIXELS, y / PIXELS);
    renderer.setRenderTarget(to);
    renderer.render(screen, camera);
  };

  return {
    texture: image.texture,
    draw: (casters, center, size, reach) => {
      const model = new Scene();
      for (const { geometry, matrix } of casters) {
        const mesh = new Mesh(geometry, heightMaterial);
        mesh.matrixAutoUpdate = false;
        mesh.matrix.copy(matrix);
        model.add(mesh);
      }
      heightMaterial.uniforms.reach.value = reach;
      const half = size / 2;
      Object.assign(camera, { left: -half, right: half, top: half, bottom: -half });
      Object.assign(camera, { near: 0, far: reach });
      camera.position.set(center.x, 0, center.z);
      camera.up.set(0, 0, 1);
      camera.lookAt(center.x, 1, center.z);
      camera.updateProjectionMatrix();

      const previous = renderer.getRenderTarget();
      renderer.setRenderTarget(image);
      renderer.clear();
      renderer.render(model, camera);
      for (const stride of BLUR_PASSES) {
        blur(image, spare, stride, 0);
        blur(spare, image, 0, stride);
      }
      renderer.setRenderTarget(previous);
    },
    dispose: () => {
      image.dispose();
      spare.dispose();
      heightMaterial.dispose();
      blurMaterial.dispose();
      screen.geometry.dispose();
    },
  };
}
