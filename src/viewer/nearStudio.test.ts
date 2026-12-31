import { BoxGeometry, ShaderLib, type WebGLProgramParametersWithUniforms } from "three";
import { expect, it } from "vitest";
import { reflectNearLights } from "./nearStudio";

it("finds its places in the shaders of the installed Three.js", () => {
  const { vertexShader, fragmentShader } = ShaderLib.standard;
  const shader = { uniforms: {}, vertexShader, fragmentShader };
  reflectNearLights(new BoxGeometry())(shader as unknown as WebGLProgramParametersWithUniforms);
  expect(shader.vertexShader).toContain("placeInPart = ");
  expect(shader.fragmentShader).toContain("vec3 nearReflection(");
  expect(shader.fragmentShader).toContain("mix(iblRadiance, near, nearShare)");
  expect(shader.fragmentShader).not.toContain("#include <lights_fragment_maps>");
});
