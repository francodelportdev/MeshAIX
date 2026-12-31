import { useCallback, useEffect, useRef, useState } from "react";
import { EXAMPLES, PART_NAMES, type Example } from "../examples/examples";
import { Header } from "../header/Header";
import { useI18n } from "../i18n/I18nContext";
import type { Language } from "../i18n/languages";
import { InspectorPanel } from "../inspector/InspectorPanel";
import { useMaterialPreview } from "../inspector/useMaterialPreview";
import { useTransformPreview } from "../inspector/useTransformPreview";
import type { Navigation } from "../viewer/navigation";
import { useScene } from "../viewer/useScene";
import { Viewer } from "../viewer/Viewer";
import { hasNativeButtons } from "../window/platform";
import { useIsMaximized } from "../window/useIsMaximized";
import { ErrorNotice } from "./ErrorNotice";
import { PartsPanel } from "./PartsPanel";
import { useShortcuts } from "./useShortcuts";

/** The main screen: the model in the center and its panels around it. */
export function Editor() {
  const { language, t } = useI18n();
  const scene = useScene();
  const { parts, openedModels, selectedId, selectPart, error, history, isEdited, openModel, edit } =
    scene;
  const transform = useTransformPreview(parts, scene);
  const material = useMaterialPreview(transform.parts, edit);
  const deletePart = useCallback(
    (partId: string) => void edit("delete_part", { part_id: partId }),
    [edit],
  );
  const deleteSelected = useCallback(() => {
    if (selectedId) deletePart(selectedId);
  }, [deletePart, selectedId]);
  useShortcuts({ undo: history.undo, redo: history.redo, deleteSelected });
  const setVisibility = (partId: string, isVisible: boolean) =>
    void edit("set_visibility", { part_id: partId, visible: isVisible });
  const navigationRef = useRef<Navigation>(null);
  const [projectName, setProjectName] = useState("");
  const isMaximized = useIsMaximized();

  const latestExample = useRef(EXAMPLES[0]);
  const shownExample = useRef<Example | null>(null);
  const openLanguage = useRef<Language | null>(null);

  const openExample = useCallback(
    async (example: Example, isTranslation = false) => {
      latestExample.current = example;
      openLanguage.current = language;
      const name = t(example.label);
      const { content, materials } = example;
      if (await openModel({ content, materials, names: PART_NAMES[language] }, isTranslation)) {
        shownExample.current = example;
        setProjectName(name);
      }
    },
    [language, openModel, t],
  );

  useEffect(() => {
    // React runs effects twice in development, and the engine must get only one request.
    if (openLanguage.current === language) return;
    const isOpen = latestExample.current === shownExample.current;
    // Names that the user may have changed stay as they are.
    if (isOpen && isEdited) return;
    void openExample(latestExample.current, isOpen);
  }, [language, openExample, isEdited]);

  // Without the bar of the system, nothing else separates the window from the ones behind.
  const hasBorder = !isMaximized && !hasNativeButtons();
  return (
    <div className={`flex h-screen flex-col ${hasBorder ? "border border-line" : ""}`}>
      <Header
        projectName={projectName}
        history={history}
        isMaximized={isMaximized}
        onOpenExample={(example) => void openExample(example)}
      />
      <div className="grid min-h-0 flex-1 grid-cols-[316px_1fr] grid-rows-2 lg:grid-cols-[232px_1fr_316px] lg:grid-rows-1">
        <PartsPanel
          parts={material.parts}
          selectedId={selectedId}
          onSelect={selectPart}
          onFrame={(part) => navigationRef.current?.framePart(part)}
          onSetVisibility={setVisibility}
        />
        <main className="relative col-start-2 row-span-2 row-start-1 min-w-0 bg-viewport lg:row-span-1">
          <Viewer
            navigationRef={navigationRef}
            parts={transform.parts}
            triedMaterial={material.tried}
            openedModels={openedModels}
            selectedId={selectedId}
            onSelect={selectPart}
          />
          {error && <ErrorNotice error={error} />}
        </main>
        <InspectorPanel
          part={material.parts.find((part) => part.id === selectedId)}
          parts={parts}
          onRename={(partId, name) => edit("rename_part", { part_id: partId, name })}
          onSetVisibility={setVisibility}
          onDelete={deletePart}
          onPreviewMaterial={material.preview}
          onCommitMaterial={material.commit}
          transform={transform}
          onPlaceOnFloor={(partId) => void edit("place_on_floor", { part_id: partId })}
          onReset={(partId) => void edit("reset_part", { part_id: partId })}
          onSelect={selectPart}
          onChangeMaterial={(partId, change) =>
            edit("set_material", { part_id: partId, ...change })
          }
        />
      </div>
    </div>
  );
}
