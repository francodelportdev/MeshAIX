import { useCallback, useEffect, useRef, useState } from "react";
import { EXAMPLES, PART_NAMES, type Example } from "../examples/examples";
import { Header } from "../header/Header";
import { useI18n } from "../i18n/I18nContext";
import type { Language } from "../i18n/languages";
import { useScene } from "../viewer/useScene";
import { Viewer } from "../viewer/Viewer";
import { ErrorNotice } from "./ErrorNotice";
import { InspectorPanel } from "./InspectorPanel";
import { PartsPanel } from "./PartsPanel";

/** The main screen: the model in the center and its panels around it. */
export function Editor() {
  const { language, t } = useI18n();
  const { parts, error, openParts } = useScene();
  const [projectName, setProjectName] = useState("");

  const latestExample = useRef(EXAMPLES[0]);
  const openLanguage = useRef<Language | null>(null);

  const openExample = useCallback(
    async (example: Example) => {
      latestExample.current = example;
      openLanguage.current = language;
      const name = t(example.label);
      if (await openParts(JSON.stringify(example.content), PART_NAMES[language])) {
        setProjectName(name);
      }
    },
    [language, openParts, t],
  );

  useEffect(() => {
    // React runs effects twice in development, and the engine must get only one request.
    if (openLanguage.current === language) return;
    void openExample(latestExample.current);
  }, [language, openExample]);

  return (
    <div className="flex h-screen flex-col">
      <Header projectName={projectName} onOpenExample={(example) => void openExample(example)} />
      <div className="flex min-h-0 flex-1">
        <PartsPanel parts={parts} />
        <main className="relative min-w-0 flex-1 bg-viewport">
          <Viewer parts={parts} />
          {error && <ErrorNotice detail={error} />}
        </main>
        <InspectorPanel />
      </div>
    </div>
  );
}
