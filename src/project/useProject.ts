import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { EXAMPLES, PART_NAMES, type Example } from "../examples/examples";
import { useI18n } from "../i18n/I18nContext";
import type { Language } from "../i18n/languages";
import {
  readFailure,
  type Ending,
  type FileErrorCode,
  type Origin,
  type SceneError,
  type SceneView,
} from "../viewer/useScene";

/** Why the last changes are not in the file. */
export interface SaveProblem {
  code: FileErrorCode;
  detail: string;
}

export interface RecentProject {
  name: string;
  path: string;
}

/** What the app knows about the open project, as Rust sends it. */
export interface ProjectStatus {
  /** Null in a new project. */
  name: string | null;
  has_file: boolean;
  /** `untouched` has no file nor anything to lose, and `draft` has changes but no file. */
  kept: "untouched" | "draft" | "saving" | "saved" | "failed";
  problem: SaveProblem | null;
  recent: RecentProject[];
}

/** Work that the app left when it closed without warning. */
export interface Draft {
  name: string | null;
  /** In milliseconds since 1970. */
  saved_at: number;
}

/** What Rust knows before opening another project. */
interface Leaving {
  /** Nothing else can open until its request ends. */
  is_agent_working: boolean;
  is_lost: boolean;
  /** Opening fails if something else was asked after this. */
  since: number;
}

type Answer = "save" | "discard" | "cancel";

export interface Project {
  name: string;
  status: ProjectStatus;
  error: SceneError | null;
  /** Tells whether to explain why the project was not saved. */
  isProblemShown: boolean;
  showProblem: (isShown: boolean) => void;
  /** The question about the changes that would be lost, while it waits for an answer. */
  leaving: { answer: (answer: Answer) => void } | null;
  /** The question about the request of the agent that is running, while it waits for an answer. */
  interrupting: { answer: (isCancelled: boolean) => void } | null;
  draft: Draft | null;
  recoverDraft: () => void;
  discardDraft: () => void;
  /** Leaves the draft for the next time that the app starts. */
  postponeDraft: () => void;
  create: () => void;
  open: () => void;
  openRecent: (path: string) => void;
  openExample: (example: Example) => void;
  save: () => void;
  saveAs: () => void;
  /** Writes the file again, over anything that is there now. */
  replaceFile: () => void;
}

const NO_PROJECT: ProjectStatus = {
  name: "",
  has_file: false,
  kept: "untouched",
  problem: null,
  recent: [],
};

/** Opens and saves projects, and asks before losing changes. */
export function useProject({
  openModel,
  openProject,
  hasOpenModel,
  isEdited,
  settle,
  cancelOpening,
}: SceneView): Project {
  const { language, t } = useI18n();
  const [status, setStatus] = useState(NO_PROJECT);
  const [error, setError] = useState<SceneError | null>(null);
  const [isProblemShown, showProblem] = useState(false);
  const [leaving, setLeaving] = useState<Project["leaving"]>(null);
  const [interrupting, setInterrupting] = useState<Project["interrupting"]>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const name = status.name ?? t("project.untitled");

  // The actions run later, so they read here what is true by then.
  const latest = useRef({ status, isEdited, name });
  useEffect(() => {
    latest.current.isEdited = isEdited;
    latest.current.name = name;
  }, [isEdited, name]);

  const shownExample = useRef<Example | null>(null);
  const openLanguage = useRef<Language | null>(null);
  const isOpening = useRef(false);
  const lastAction = useRef<Promise<void>>(Promise.resolve());

  /** Runs the actions one by one, because each one may wait for an answer of the user. */
  const run = useCallback((action: () => Promise<unknown>) => {
    lastAction.current = lastAction.current.then(async () => {
      setError(null);
      try {
        await action();
      } catch (cause) {
        setError(readFailure(cause));
      }
    });
  }, []);

  const saveAs = useCallback(async () => {
    const texts = {
      title: t("project.saveTitle"),
      file_type: t("project.fileType"),
      file_name: latest.current.name,
    };
    await settle();
    const isSaved = await invoke<boolean>("save_project_as", { texts });
    // It has the name of its file now, so it is not translated anymore.
    if (isSaved) shownExample.current = null;
    return isSaved;
  }, [settle, t]);

  const findLosses = useCallback(async () => {
    await settle();
    return invoke<Leaving>("would_lose_changes");
  }, [settle]);

  /** Asks if something would be lost. Gives what opening needs, or null if the project stays. */
  const leave = useCallback(async () => {
    let losses = await findLosses();
    if (losses.is_agent_working) {
      const isCancelled = await new Promise<boolean>((answer) => setInterrupting({ answer }));
      setInterrupting(null);
      if (!isCancelled) return null;
      await invoke("cancel_message");
      losses = await findLosses();
    }
    const { is_lost, since } = losses;
    if (!is_lost) return since;
    const answer = await new Promise<Answer>((answer) => setLeaving({ answer }));
    setLeaving(null);
    const canLeave = answer === "save" ? await saveAs() : answer === "discard";
    return canLeave ? since : null;
  }, [findLosses, saveAs]);

  const showModel = useCallback(async (open: () => Promise<Ending>, example: Example | null) => {
    isOpening.current = true;
    const ending = await open();
    isOpening.current = false;
    if (ending === "shown") shownExample.current = example;
    return ending;
  }, []);

  const showExample = useCallback(
    (example: Example, keepsView: boolean, since: number) => {
      const { content, materials, label } = example;
      const model = { content, materials, names: PART_NAMES[language], projectName: t(label) };
      return showModel(() => openModel(model, keepsView, since), example);
    },
    [language, openModel, showModel, t],
  );

  /** Opens something else if the project can go, asking again if it changes in the meantime. */
  const replaceProject = useCallback(
    async (open: (since: number) => Promise<Ending>): Promise<Ending> => {
      for (;;) {
        const since = await leave();
        if (since === null) return "cancelled";
        const ending = await open(since);
        if (ending !== "outdated") return ending;
      }
    },
    [leave],
  );

  const openOrigin = useCallback(
    (origin: Origin) =>
      replaceProject((since) => showModel(() => openProject(origin, since), null)),
    [openProject, replaceProject, showModel],
  );

  /** Runs an action that opens something else, instead of what is still opening. */
  const runOpening = useCallback(
    (action: () => Promise<unknown>) => {
      if (isOpening.current) cancelOpening();
      run(action);
    },
    [cancelOpening, run],
  );

  const openFrom = useCallback(
    (origin: Origin) => runOpening(() => openOrigin(origin)),
    [openOrigin, runOpening],
  );

  const open = useCallback(
    () =>
      runOpening(async () => {
        const texts = {
          title: t("project.openTitle"),
          file_type: t("project.fileType"),
          file_name: "",
        };
        // Before asking, because the model can still change while this dialog is open.
        if (await invoke<boolean>("pick_project", { texts })) await openOrigin({ from: "picked" });
      }),
    [openOrigin, runOpening, t],
  );

  const write = useCallback(
    (replaces: boolean) =>
      run(async () => {
        if (!latest.current.status.has_file) return saveAs();
        // What the user just confirmed in a field has to be in the file.
        await settle();
        await invoke("save_project", { replaces });
        showProblem(latest.current.status.problem !== null);
      }),
    [run, saveAs, settle],
  );

  const offerDraft = useCallback(async () => {
    setDraft(await invoke<Draft | null>("abandoned_draft"));
  }, []);

  useEffect(() => {
    const updates = new Channel<ProjectStatus>((next) => {
      const { problem } = latest.current.status;
      latest.current.status = next;
      setStatus(next);
      if (next.problem?.code !== problem?.code) showProblem(next.problem !== null);
    });
    invoke("watch_project", { updates }).catch((cause: unknown) => setError(readFailure(cause)));
  }, []);

  useEffect(() => {
    // React runs effects twice in development, and the engine must get only one request.
    if (openLanguage.current === language) return;
    const isFirst = openLanguage.current === null;
    openLanguage.current = language;
    if (isFirst) {
      run(async () => {
        // The page loaded again, and the work of the user is still there.
        if (await hasOpenModel()) return;
        await showExample(EXAMPLES[0], false, (await findLosses()).since);
      });
      run(offerDraft);
      return;
    }
    run(async () => {
      // Names that the user may have changed stay as they are.
      if (!shownExample.current || latest.current.isEdited) return;
      const { is_agent_working, is_lost, since } = await findLosses();
      if (!is_lost && !is_agent_working) await showExample(shownExample.current, true, since);
    });
  }, [findLosses, hasOpenModel, language, offerDraft, run, showExample]);

  useEffect(() => {
    const unlisten = listen("close-blocked", () =>
      run(async () => {
        if ((await leave()) !== null) await invoke("close_without_saving");
      }),
    );
    unlisten.catch(console.error);
    return () => {
      unlisten.then((stop) => stop(), console.error);
    };
  }, [leave, run]);

  const actions = useMemo(
    () => ({
      recoverDraft: () => {
        setDraft(null);
        runOpening(async () => {
          // One that does not open must not hide the others.
          if ((await openOrigin({ from: "draft" })) === "failed") await offerDraft();
        });
      },
      discardDraft: () => {
        setDraft(null);
        run(async () => {
          await invoke("discard_draft");
          await offerDraft();
        });
      },
      postponeDraft: () => setDraft(null),
      create: () => openFrom({ from: "new" }),
      open,
      openRecent: (path: string) => openFrom({ from: "recent", path }),
      openExample: (example: Example) =>
        runOpening(() => replaceProject((since) => showExample(example, false, since))),
      save: () => write(false),
      saveAs: () => run(saveAs),
      replaceFile: () => write(true),
    }),
    [
      offerDraft,
      open,
      openFrom,
      openOrigin,
      replaceProject,
      run,
      runOpening,
      saveAs,
      showExample,
      write,
    ],
  );
  return {
    name,
    status,
    error,
    isProblemShown,
    showProblem,
    leaving,
    interrupting,
    draft,
    ...actions,
  };
}
