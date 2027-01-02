import { useI18n } from "../i18n/I18nContext";
import type { ConnectionProblem } from "./useConnections";

/** Says what failed and what to do about it, with the technical message folded. */
export function ProblemNotice({ problem, title }: { problem: ConnectionProblem; title?: string }) {
  const { t } = useI18n();
  if (problem.code === "check_cancelled") return null;
  return (
    <div role="alert" className="rounded-lg border border-danger p-4">
      {title && <p className="mb-1 font-semibold text-danger">{title}</p>}
      <p>{t(`problem.${problem.code}`)}</p>
      <details className="mt-2 text-[13px] text-muted">
        <summary className="cursor-pointer">{t("error.details")}</summary>
        <p className="mt-2 max-h-40 overflow-y-auto font-mono break-words" lang="en">
          {problem.detail}
        </p>
      </details>
    </div>
  );
}
