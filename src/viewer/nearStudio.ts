import {
  BackSide,
  type BufferGeometry,
  type IUniform,
  Mesh,
  PMREMGenerator,
  Scene,
  ShaderChunk,
  ShaderMaterial,
  Sphere,
  SphereGeometry,
  type Texture,
  type WebGLProgramParametersWithUniforms,
  type WebGLRenderer,
} from "three";

const VERTEX_SHADER = /* glsl */ `
  varying vec3 direction;

  void main() {
    direction = position;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

/** Gray, without edges: from a dark floor to a bright ceiling, with a few soft lamps. */
const FRAGMENT_SHADER = /* glsl */ `
  varying vec3 direction;

  float lamp(vec3 toLamp, float focus) {
    return exp(focus * (dot(normalize(direction), normalize(toLamp)) - 1.0));
  }

  void main() {
    float light = mix(0.12, 0.6, smoothstep(-0.7, 0.8, normalize(direction).y));
    light += 1.5 * lamp(vec3(-0.6, 0.45, 1.0), 9.0);
    light += 1.0 * lamp(vec3(1.0, 0.1, 0.5), 12.0);
    light += 1.0 * lamp(vec3(0.1, 1.0, -0.2), 5.0);
    light += 1.1 * lamp(vec3(0.7, 0.4, -1.0), 9.0);
    light += 0.9 * lamp(vec3(-1.0, 0.2, -0.5), 12.0);
    gl_FragColor = vec4(vec3(light), 1.0);
  }
`;

/** The studio around each part, shared by every material. Empty until it is drawn. */
export const NEAR_STUDIO: IUniform<Texture | null> = { value: null };

/** Draws the soft lights that flat metals reflect. */
export function createNearStudio(renderer: WebGLRenderer): Texture {
  const generator = new PMREMGenerator(renderer);
  const room = new Scene();
  const geometry = new SphereGeometry(10, 32, 16);
  const material = new ShaderMaterial({
    vertexShader: VERTEX_SHADER,
    fragmentShader: FRAGMENT_SHADER,
    side: BackSide,
  });
  room.add(new Mesh(geometry, material));
  const { texture } = generator.fromScene(room);
  generator.dispose();
  geometry.dispose();
  material.dispose();
  return texture;
}

const PLACE_IN_PART = /* glsl */ `
  #include <begin_vertex>
  placeInPart = mat3(modelMatrix) * (position - partCenter);
  placeInPart /= partRadius * length(modelMatrix[0].xyz);
`;

const NEAR_REFLECTION = /* glsl */ `
  uniform samplerCube nearStudio;
  varying vec3 placeInPart;

  // How far the lights are from the center of the part, in times its size.
  const float LIGHTS_DISTANCE = 1.5;

  // Both normals and places change along a curve, but only places do on a flat side.
  float flatness() {
    float curvature = length(fwidth(vNormal)) / max(length(fwidth(placeInPart)), 1e-9);
    return 1.0 - smoothstep(0.05, 0.3, curvature);
  }

  #ifdef ENVMAP_TYPE_PMREM
  vec3 nearReflection(vec3 viewDir, vec3 normal, float roughness) {
    vec3 ray = transformDirectionByInverseViewMatrix(reflect(-viewDir, normal), viewMatrix);
    vec3 start = placeInPart / LIGHTS_DISTANCE;
    float along = dot(start, ray);
    float reach = sqrt(max(along * along + 1.0 - dot(start, start), 0.0)) - along;
    vec3 lit = start + ray * reach;
    return textureLod(nearStudio, envMapRotation * lit, roughnessToMip(roughness)).rgb;
  }
  #endif

  void main() {
`;

const RADIANCE = "radiance += iblRadiance;";

const MIXED_RADIANCE = /* glsl */ `
  float nearShare = smoothstep(0.5, 0.9, metalnessFactor) * flatness();
  if (nearShare > 0.0) {
    vec3 near = nearReflection(geometryViewDir, geometryNormal, material.roughness);
    iblRadiance = mix(iblRadiance, near, nearShare);
  }
  ${RADIANCE}
`;

/**
 * Makes the flat sides of a metal part reflect lights that are close to it.
 *
 * A flat side sees a single spot of a far studio, so it would look like matte paint.
 */
export function reflectNearLights(geometry: BufferGeometry) {
  if (!geometry.boundingSphere) geometry.computeBoundingSphere();
  const { center, radius } = geometry.boundingSphere ?? new Sphere();
  return (shader: WebGLProgramParametersWithUniforms) => {
    Object.assign(shader.uniforms, {
      nearStudio: NEAR_STUDIO,
      partCenter: { value: center },
      partRadius: { value: Math.max(radius, Number.EPSILON) },
    });
    shader.vertexShader = shader.vertexShader
      .replace(
        "void main() {",
        "uniform vec3 partCenter;\nuniform float partRadius;\nvarying vec3 placeInPart;\nvoid main() {",
      )
      .replace("#include <begin_vertex>", PLACE_IN_PART);
    shader.fragmentShader = shader.fragmentShader
      .replace("void main() {", NEAR_REFLECTION)
      .replace(
        "#include <lights_fragment_maps>",
        ShaderChunk.lights_fragment_maps.replace(RADIANCE, MIXED_RADIANCE),
      );
  };
}
