import { LoaderCircle } from "lucide-react";
import { useI18n } from "../i18n/I18nContext";

/** Says why the model cannot be changed while the agent works. */
export function AgentNotice() {
  const { t } = useI18n();
  return (
    <p
      role="status"
      // Below and out of the way of the mouse, because looking around still works.
      className="pointer-events-none absolute inset-x-4 bottom-4 mx-auto flex w-fit items-center gap-3 rounded-lg border border-line bg-panel px-4 py-3"
    >
      <LoaderCircle
        size={18}
        className="shrink-0 text-accent motion-safe:animate-spin"
        aria-hidden="true"
      />
      {t("agent.working")}
    </p>
  );
}
