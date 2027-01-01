import type { ReactNode } from "react";
import { useI18n } from "../i18n/I18nContext";
import type { SceneError } from "../viewer/useScene";
import { ERROR_MESSAGES } from "./errorMessages";

/** Says in plain words what went wrong, with the technical message folded. */
export function ErrorNotice({
  error,
  title,
  children,
}: {
  error: SceneError;
  /** What failed, if the reason alone does not tell it. */
  title?: string;
  /** What the user can do about it. */
  children?: ReactNode;
}) {
  const { t } = useI18n();
  return (
    <div role="alert" className="relative rounded-lg border border-line bg-panel p-4">
      {title && <p className="mb-1 pr-10 font-semibold">{title}</p>}
      <p>{t(ERROR_MESSAGES[error.code])}</p>
      <details className="mt-2 text-[13px] text-muted">
        <summary className="cursor-pointer">{t("error.details")}</summary>
        <p className="mt-2 max-h-40 overflow-y-auto font-mono break-words" lang="en">
          {error.detail}
        </p>
      </details>
      {children}
    </div>
  );
}
