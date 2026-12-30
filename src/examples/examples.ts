import spanishNames from "../../examples/names/es.json";
import spokedWheel from "../../examples/spoked-wheel.json";
import sword from "../../examples/sword.json";
import tavernTable from "../../examples/tavern-table.json";
import treasureChest from "../../examples/treasure-chest.json";
import vase from "../../examples/vase.json";
import type { Language, MessageKey } from "../i18n/languages";

/** The names of the parts in each language, by the ones in the files. */
export type PartNames = Record<string, string>;

interface ExamplePart {
  name: string;
  [field: string]: unknown;
}

export interface Example {
  label: MessageKey;
  /** The parts to create, as `set_parts` takes them. */
  content: { parts: ExamplePart[] };
}

/** A file with only a shape becomes a part that rests on the floor. */
function onePart(name: string, shape: object): Example["content"] {
  return { parts: [{ name, shape, place: { on: "ground" } }] };
}

/** The models of the Examples menu. The first one shows when the app opens. */
export const EXAMPLES: Example[] = [
  { label: "example.treasureChest", content: treasureChest },
  { label: "example.tavernTable", content: tavernTable },
  { label: "example.sword", content: sword },
  { label: "example.spokedWheel", content: onePart("Spoked wheel", spokedWheel) },
  { label: "example.vase", content: onePart("Vase", vase) },
];

export const PART_NAMES: Record<Language, PartNames> = { en: {}, es: spanishNames };
