import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import type { SceneError } from "../viewer/useScene";

const MESSAGES: Record<SceneError["code"], MessageKey> = {
  not_opened: "error.open",
  invalid_request: "error.change",
  invalid_shape: "error.change",
  invalid_name: "error.name",
  unknown_part: "error.unknownPart",
  cancelled: "error.cancelled",
  engine_stopped: "error.engine",
};

/** Says in plain words what went wrong, with the technical message folded. */
export function ErrorNotice({ error }: { error: SceneError }) {
  const { t } = useI18n();
  return (
    <div
      role="alert"
      className="absolute inset-x-4 top-4 mx-auto max-w-lg rounded-lg border border-line bg-panel p-4"
    >
      <p>{t(MESSAGES[error.code])}</p>
      <details className="mt-2 text-[13px] text-muted">
        <summary className="cursor-pointer">{t("error.details")}</summary>
        <p className="mt-2 max-h-40 overflow-y-auto font-mono break-words" lang="en">
          {error.detail}
        </p>
      </details>
    </div>
  );
}
