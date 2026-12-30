import { useCallback, useEffect, useRef, useState } from "react";
import { EXAMPLES, PART_NAMES, type Example } from "../examples/examples";
import { Header } from "../header/Header";
import { useI18n } from "../i18n/I18nContext";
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

  const openExample = useCallback(
    async (example: Example) => {
      // Kept as text, so changing the language later does not rename an open project.
      const name = t(example.label);
      if (await openParts(JSON.stringify(example.content), PART_NAMES[language])) {
        setProjectName(name);
      }
    },
    [language, openParts, t],
  );

  const hasStarted = useRef(false);
  useEffect(() => {
    // React runs effects twice in development, and changing the language runs this one again.
    if (hasStarted.current) return;
    hasStarted.current = true;
    void openExample(EXAMPLES[0]);
  }, [openExample]);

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
