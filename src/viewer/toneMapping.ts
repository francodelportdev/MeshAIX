import { CustomToneMapping, ShaderChunk } from "three";

const PLACEHOLDER = "vec3 CustomToneMapping( vec3 color ) { return color; }";

/** Leaves the colors as they are and only softens what is too bright for the screen. */
const SOFT_HIGHLIGHTS = /* glsl */ `
  vec3 CustomToneMapping( vec3 color ) {
    const float START = 0.8;
    const float WHITENING = 0.15;
    float peak = max(color.r, max(color.g, color.b));
    if (peak < START) return color;
    float room = 1.0 - START;
    float softPeak = 1.0 - room * room / (peak - START + room);
    float whiteness = 1.0 - 1.0 / (WHITENING * (peak - softPeak) + 1.0);
    return mix(color * softPeak / peak, vec3(softPeak), whiteness);
  }
`;

/**
 * Makes the materials show the color the user picked, and returns the mode to use.
 *
 * The ones of Three.js change it: the neutral one turns dark grays black and tints dark metals.
 */
export function faithfulToneMapping(): typeof CustomToneMapping {
  ShaderChunk.tonemapping_pars_fragment = ShaderChunk.tonemapping_pars_fragment.replace(
    PLACEHOLDER,
    SOFT_HIGHLIGHTS,
  );
  return CustomToneMapping;
}
