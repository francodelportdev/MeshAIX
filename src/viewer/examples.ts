export interface Example {
  name: string;
  recipe: string;
}

const FILES = import.meta.glob<string>("../../examples/*.json", {
  query: "?raw",
  import: "default",
  eager: true,
});

function fileName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1, -".json".length);
}

/** Recipes from the `examples` folder, in alphabetical order. */
export const EXAMPLES: Example[] = Object.entries(FILES).map(([path, recipe]) => ({
  name: fileName(path),
  // Prettier writes one line per point, which would cover the model.
  recipe: JSON.stringify(JSON.parse(recipe)),
}));
