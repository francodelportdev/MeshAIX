/** A request that changes some parts of an example. */
export interface ExampleChange {
  name: string;
  /** Without a list of `parts`, the file moves, turns or scales one. */
  isTransform: boolean;
  request: string;
}

export interface Example {
  name: string;
  /** The content of the file, to show it. */
  recipe: string;
  /** The parts to create. A file with only a shape is one part. */
  request: string;
  changes: ExampleChange[];
}

type Files = Record<string, string>;

// Vite needs the options written in each call.
const EXAMPLE_FILES: Files = import.meta.glob<string>("../../examples/*.json", {
  query: "?raw",
  import: "default",
  eager: true,
});
const CHANGE_FILES: Files = import.meta.glob<string>("../../examples/changes/*/*.json", {
  query: "?raw",
  import: "default",
  eager: true,
});

function fileName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1, -".json".length);
}

function createExample([path, text]: [string, string]): Example {
  const name = fileName(path);
  const content = JSON.parse(text) as object;
  return {
    name,
    // Prettier writes one line per point, which would cover the model.
    recipe: JSON.stringify(content),
    request: JSON.stringify("parts" in content ? content : { parts: [{ name, shape: content }] }),
    changes: Object.entries(CHANGE_FILES)
      .filter(([changePath]) => changePath.includes(`/changes/${name}/`))
      .map(([changePath, request]) => ({
        name: fileName(changePath),
        isTransform: !("parts" in (JSON.parse(request) as object)),
        request,
      })),
  };
}

/** Recipes from the `examples` folder, in alphabetical order. */
export const EXAMPLES: Example[] = Object.entries(EXAMPLE_FILES).map(createExample);
