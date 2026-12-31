/** A color as people pick it: its hue in degrees, and the rest from 0 to 1. */
export interface Hsv {
  hue: number;
  saturation: number;
  value: number;
}

/** Turns a color such as `#8a5a33` into its hue, saturation and value. */
export function toHsv(color: string): Hsv {
  const [red, green, blue] = [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16) / 255);
  const value = Math.max(red, green, blue);
  const range = value - Math.min(red, green, blue);
  const sector = () => {
    if (value === red) return ((green - blue) / range + 6) % 6;
    if (value === green) return (blue - red) / range + 2;
    return (red - green) / range + 4;
  };
  return {
    hue: range === 0 ? 0 : sector() * 60,
    saturation: value === 0 ? 0 : range / value,
    value,
  };
}

/** Turns a hue, saturation and value into a color such as `#8a5a33`. */
export function toHex({ hue, saturation, value }: Hsv): string {
  const channel = (offset: number) => {
    const position = (offset + hue / 60) % 6;
    const share = value * (1 - saturation * Math.max(0, Math.min(position, 4 - position, 1)));
    return Math.round(share * 255)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(5)}${channel(3)}${channel(1)}`;
}

/** Reads a color that someone typed, such as `8A5A33` or `#fff`. Null if it is not one. */
export function parseColor(text: string): string | null {
  const digits = /^#?([0-9a-f]{6}|[0-9a-f]{3})$/i.exec(text.trim())?.[1].toLowerCase();
  if (!digits) return null;
  return digits.length === 6 ? `#${digits}` : `#${digits.replace(/./g, "$&$&")}`;
}
