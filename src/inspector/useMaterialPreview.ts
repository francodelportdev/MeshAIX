import { useCallback, useMemo, useRef, useState } from "react";
import type { Material, ScenePart } from "../viewer/scene";
import type { SceneView } from "../viewer/useScene";

/** A material that is being tried on a part. */
export interface TriedMaterial {
  partId: string;
  change: Partial<Material>;
}

export interface MaterialPreview {
  tried: TriedMaterial | null;
  /** The parts of the model, with the material that is being tried. */
  parts: ScenePart[];
  /** Shows a material without changing the model. */
  preview: (partId: string, change: Partial<Material>) => void;
  /** Changes the model to what is shown, as one step to undo. Without a preview, does nothing. */
  commit: () => void;
  /** Goes back to the model as it is. */
  cancel: () => void;
}

/** Shows a material while the user drags a control, before the engine knows about it. */
export function useMaterialPreview(parts: ScenePart[], edit: SceneView["edit"]): MaterialPreview {
  const [tried, setTried] = useState<TriedMaterial | null>(null);
  const uncommitted = useRef<TriedMaterial | null>(null);

  const preview = useCallback((partId: string, change: Partial<Material>) => {
    const previous = uncommitted.current?.partId === partId ? uncommitted.current.change : {};
    uncommitted.current = { partId, change: { ...previous, ...change } };
    setTried(uncommitted.current);
  }, []);

  const commit = useCallback(() => {
    const sent = uncommitted.current;
    if (!sent) return;
    uncommitted.current = null;
    // Kept until the engine answers, or the old material would flash. A new drag replaces it.
    void edit("set_material", { part_id: sent.partId, ...sent.change }).then(() =>
      setTried((current) => (current === sent ? null : current)),
    );
  }, [edit]);

  const cancel = useCallback(() => {
    uncommitted.current = null;
    setTried(null);
  }, []);

  const shown = useMemo(
    () =>
      parts.map((part) =>
        part.id === tried?.partId
          ? { ...part, material: { ...part.material, ...tried.change } }
          : part,
      ),
    [parts, tried],
  );
  return { tried, parts: shown, preview, commit, cancel };
}
