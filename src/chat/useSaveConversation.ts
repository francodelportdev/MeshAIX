import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import { readFailure, type SceneError } from "../viewer/useScene";

const NOTICE_TIME = 3000;

/** Saves the conversation in a file that the user picks. */
export function useSaveConversation(projectName: string) {
  const { t } = useI18n();
  const [isSaved, setIsSaved] = useState(false);
  const [error, setError] = useState<SceneError | null>(null);

  useEffect(() => {
    if (!isSaved) return;
    const timer = setTimeout(() => setIsSaved(false), NOTICE_TIME);
    return () => clearTimeout(timer);
  }, [isSaved]);

  const save = useCallback(async () => {
    const texts = {
      title: t("chat.saveTitle"),
      file_type: t("chat.fileType"),
      file_name: t("chat.fileName").replace("{name}", () => projectName),
    };
    setError(null);
    try {
      setIsSaved(await invoke<boolean>("save_conversation", { texts }));
    } catch (cause) {
      setError(readFailure(cause));
    }
  }, [projectName, t]);

  return { isSaved, error, save };
}
