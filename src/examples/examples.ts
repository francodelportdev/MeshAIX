import { materials, parts as partMaterials } from "../../examples/materials.json";
import spanishNames from "../../examples/names/es.json";
import spokedWheel from "../../examples/spoked-wheel.json";
import sword from "../../examples/sword.json";
import tavernTable from "../../examples/tavern-table.json";
import treasureChest from "../../examples/treasure-chest.json";
import vase from "../../examples/vase.json";
import type { Language, MessageKey } from "../i18n/languages";

/** The names of the parts in each language, by the ones in the files. */
export type PartNames = Record<string, string>;

/** A change of the material of a part, as the engine takes it. */
export interface MaterialRequest {
  part_id: string;
  color: string;
  metallic: number;
  roughness: number;
}

interface ExamplePart {
  name: string;
  [field: string]: unknown;
}

export interface Example {
  label: MessageKey;
  /** The parts to create, as `set_parts` takes them. */
  content: { parts: ExamplePart[] };
  materials: MaterialRequest[];
}

/** A file with only a shape becomes a part that rests on the floor. */
function onePart(name: string, shape: object): Example["content"] {
  return { parts: [{ name, shape, place: { on: "ground" } }] };
}

function materialsOf(example: keyof typeof partMaterials): MaterialRequest[] {
  return Object.entries(partMaterials[example]).map(([part_id, name]) => ({
    part_id,
    ...materials[name as keyof typeof materials],
  }));
}

/** The models of the Examples menu. The first one shows when the app opens. */
export const EXAMPLES: Example[] = [
  {
    label: "example.treasureChest",
    content: treasureChest,
    materials: materialsOf("treasure-chest"),
  },
  { label: "example.tavernTable", content: tavernTable, materials: materialsOf("tavern-table") },
  { label: "example.sword", content: sword, materials: materialsOf("sword") },
  {
    label: "example.spokedWheel",
    content: onePart("Spoked wheel", spokedWheel),
    materials: materialsOf("spoked-wheel"),
  },
  { label: "example.vase", content: onePart("Vase", vase), materials: materialsOf("vase") },
];

export const PART_NAMES: Record<Language, PartNames> = { en: {}, es: spanishNames };
