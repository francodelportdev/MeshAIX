import { useI18n } from "../i18n/I18nContext";

/** Says in plain words that a model did not open, with the technical message folded. */
export function ErrorNotice({ detail }: { detail: string }) {
  const { t } = useI18n();
  return (
    <div
      role="alert"
      className="absolute inset-x-4 top-4 mx-auto max-w-lg rounded-lg border border-line bg-panel p-4"
    >
      <p>{t("error.open")}</p>
      <details className="mt-2 text-[13px] text-muted">
        <summary className="cursor-pointer">{t("error.details")}</summary>
        <p className="mt-2 max-h-40 overflow-y-auto font-mono break-words" lang="en">
          {detail}
        </p>
      </details>
    </div>
  );
}
