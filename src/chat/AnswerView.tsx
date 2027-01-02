import { useI18n } from "../i18n/I18nContext";
import { BUTTON_CLASS } from "../project/buttons";
import { isMac } from "../window/platform";
import { describeWarnings, listNames } from "./plainWords";
import type { ChatAnswer, ChatProblem } from "./useChat";

/** Says what failed and what to do about it, with the technical message folded. */
export function ProblemText({
  problem,
  applied,
  onRetry,
}: {
  problem: ChatProblem;
  /** What stayed in the model. */
  applied?: string;
  /** Without it, there is no button. */
  onRetry?: () => void;
}) {
  const { t } = useI18n();
  return (
    <div role="alert">
      <p>
        <strong className="text-danger">{t("chat.failed")}</strong> {t(`problem.${problem.code}`)}
      </p>
      {applied && <p className="mt-1">{applied}</p>}
      <div className="mt-2 flex flex-wrap items-start gap-3">
        {onRetry && (
          <button className={BUTTON_CLASS.other} onClick={onRetry}>
            {t("chat.retry")}
          </button>
        )}
        {problem.detail && (
          <details className="min-w-0 flex-1 basis-48 self-center text-[13px] text-muted">
            <summary className="cursor-pointer">{t("error.details")}</summary>
            <p className="mt-1 font-mono break-words" lang="en">
              {problem.detail}
            </p>
          </details>
        )}
      </div>
    </div>
  );
}

/** Shows how a request ended: the answer, the warnings, what stayed if it failed and the tokens. */
export function AnswerView({
  answer,
  canUndo,
  onRetry,
}: {
  answer: ChatAnswer;
  /** Tells whether the last step to undo is this request. */
  canUndo: boolean;
  onRetry?: () => void;
}) {
  const { language, t } = useI18n();
  const { reply, problem, changes, tokens } = answer;
  const warnings = describeWarnings(answer.warnings, language, t);
  const list = (names: string[]) => () => listNames(names, language, t);

  const describeApplied = () => {
    const { changed, deleted } = changes;
    if (changed.length + deleted.length === 0) return t("chat.nothingChanged");
    const lines = [];
    if (changed.length > 0) lines.push(t("chat.applied").replace("{parts}", list(changed)));
    if (deleted.length > 0) lines.push(t("chat.removed").replace("{parts}", list(deleted)));
    lines.push(t("chat.restNotApplied"));
    if (canUndo) lines.push(t("chat.undoHint").replace("{keys}", isMac() ? "Cmd+Z" : "Ctrl+Z"));
    return lines.join(" ");
  };

  return (
    <div className="grid min-w-0 gap-1">
      {answer.is_cancelled ? (
        <p>{t("chat.cancelled")}</p>
      ) : (
        (reply || !problem) && (
          <p className="break-words whitespace-pre-wrap">{reply || t("chat.done")}</p>
        )
      )}
      {problem && <ProblemText problem={problem} applied={describeApplied()} onRetry={onRetry} />}
      {warnings && <p className="text-[13px] text-muted">{warnings}</p>}
      {tokens !== null && (
        <p className="text-xs text-muted">
          {t(answer.are_tokens_cut ? "chat.tokensCut" : "chat.tokens").replace(
            "{count}",
            tokens.toLocaleString(language),
          )}
        </p>
      )}
    </div>
  );
}
