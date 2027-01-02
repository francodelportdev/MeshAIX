import { useI18n } from "../i18n/I18nContext";
import { BUTTON_CLASS } from "./buttons";
import { Dialog } from "./Dialog";
import type { Project } from "./useProject";

/** Asks before losing changes or the work of the agent, and offers the ones that a crash left. */
export function ProjectDialogs({ project }: { project: Project }) {
  const { language, t } = useI18n();
  const { leaving, interrupting, draft, status } = project;
  if (interrupting) {
    return (
      <Dialog
        title={t("interrupt.title")}
        text={t("interrupt.text")}
        onClose={() => interrupting.answer(false)}
      >
        <button className={BUTTON_CLASS.main} onClick={() => interrupting.answer(false)}>
          {t("interrupt.keep")}
        </button>
        <button className={BUTTON_CLASS.other} onClick={() => interrupting.answer(true)}>
          {t("interrupt.cancel")}
        </button>
      </Dialog>
    );
  }
  if (leaving) {
    const text = t(status.has_file ? "leave.text" : "leave.textNoFile");
    return (
      <Dialog
        title={t("leave.title")}
        text={text.replace("{name}", () => project.name)}
        onClose={() => leaving.answer("cancel")}
      >
        <button className={BUTTON_CLASS.main} onClick={() => leaving.answer("save")}>
          {t("menu.saveAs")}
        </button>
        <button className={BUTTON_CLASS.other} onClick={() => leaving.answer("discard")}>
          {t("leave.discard")}
        </button>
        <button className={BUTTON_CLASS.other} onClick={() => leaving.answer("cancel")}>
          {t("leave.cancel")}
        </button>
      </Dialog>
    );
  }
  if (!draft) return null;
  const date = new Intl.DateTimeFormat(language, { dateStyle: "long", timeStyle: "short" });
  const name = draft.name ?? t("project.untitled");
  return (
    <Dialog
      title={t("recover.title")}
      text={t("recover.text")
        .replace("{date}", () => date.format(draft.saved_at))
        .replace("{name}", () => name)}
      onClose={project.postponeDraft}
    >
      <button className={BUTTON_CLASS.main} onClick={project.recoverDraft}>
        {t("recover.recover")}
      </button>
      <button className={BUTTON_CLASS.other} onClick={project.discardDraft}>
        {t("recover.discard")}
      </button>
    </Dialog>
  );
}
