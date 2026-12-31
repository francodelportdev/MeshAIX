import { ShaderChunk } from "three";
import { expect, it } from "vitest";
import { faithfulToneMapping } from "./toneMapping";

it("replaces the tone mapping of the installed Three.js", () => {
  const original = ShaderChunk.tonemapping_pars_fragment;
  faithfulToneMapping();
  expect(ShaderChunk.tonemapping_pars_fragment).not.toBe(original);
  expect(ShaderChunk.tonemapping_pars_fragment.match(/vec3 CustomToneMapping\(/g)).toHaveLength(1);
});
