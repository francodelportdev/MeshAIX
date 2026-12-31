import type { ScenePart } from "../viewer/scene";

const FLOOR = "ground";

/** Leaves only what tells names apart, like the alias that the engine makes from them. */
function plainName(name: string): string {
  const plain = name.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "").normalize("NFC");
  return plain.match(/[\p{Alphabetic}\p{N}]+/gu)?.join("-") ?? "";
}

/** Tells whether the engine can make an alias from a name. */
export function isUsableName(name: string): boolean {
  const plain = plainName(name);
  return plain !== "" && plain !== FLOOR;
}

/** Tells whether another part has the same name, or one that only differs in accents or case. */
export function isNameTaken(name: string, partId: string, parts: ScenePart[]): boolean {
  const plain = plainName(name);
  return parts.some((part) => part.id !== partId && plainName(part.name) === plain);
}
