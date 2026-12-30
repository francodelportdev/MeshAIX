import { useCallback, useEffect, useRef, useState } from "react";
import { EXAMPLES, PART_NAMES, type Example } from "../examples/examples";
import { Header } from "../header/Header";
import { useI18n } from "../i18n/I18nContext";
import type { Language } from "../i18n/languages";
import { useScene } from "../viewer/useScene";
import { Viewer } from "../viewer/Viewer";
import { hasNativeButtons } from "../window/platform";
import { useIsMaximized } from "../window/useIsMaximized";
import { ErrorNotice } from "./ErrorNotice";
import { InspectorPanel } from "./InspectorPanel";
import { PartsPanel } from "./PartsPanel";

/** The main screen: the model in the center and its panels around it. */
export function Editor() {
  const { language, t } = useI18n();
  const { parts, openedModels, selectedId, selectPart, error, openParts } = useScene();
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
      if (await openParts(JSON.stringify(example.content), PART_NAMES[language], isTranslation)) {
        shownExample.current = example;
        setProjectName(name);
      }
    },
    [language, openParts, t],
  );

  useEffect(() => {
    // React runs effects twice in development, and the engine must get only one request.
    if (openLanguage.current === language) return;
    void openExample(latestExample.current, latestExample.current === shownExample.current);
  }, [language, openExample]);

  // Without the bar of the system, nothing else separates the window from the ones behind.
  const hasBorder = !isMaximized && !hasNativeButtons();
  return (
    <div className={`flex h-screen flex-col ${hasBorder ? "border border-line" : ""}`}>
      <Header
        projectName={projectName}
        isMaximized={isMaximized}
        onOpenExample={(example) => void openExample(example)}
      />
      <div className="grid min-h-0 flex-1 grid-cols-[316px_1fr] grid-rows-2 lg:grid-cols-[232px_1fr_316px] lg:grid-rows-1">
        <PartsPanel parts={parts} />
        <main className="relative col-start-2 row-span-2 row-start-1 min-w-0 bg-viewport lg:row-span-1">
          <Viewer
            parts={parts}
            openedModels={openedModels}
            selectedId={selectedId}
            onSelect={selectPart}
          />
          {error && <ErrorNotice detail={error} />}
        </main>
        <InspectorPanel part={parts.find((part) => part.id === selectedId)} />
      </div>
    </div>
  );
}
