import { useEffect, useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import type { Opening } from "../viewer/useScene";
import { BUTTON_CLASS } from "./buttons";

/** Most projects open before this, in milliseconds, and the notice would only flash. */
const DELAY = 400;

/** Says that another model is opening, how much is ready, and lets the user stop it. */
export function OpeningNotice({
  opening: { share, canCancel },
  onCancel,
}: {
  opening: Opening;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  const [isLate, setIsLate] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setIsLate(true), DELAY);
    return () => clearTimeout(timer);
  }, []);
  if (!isLate) return null;

  const percent = share === null ? null : Math.round(share * 100);
  return (
    <div className="rounded-lg border border-line bg-panel p-4">
      <div className="flex min-h-10 items-center gap-3">
        <p role="status" className="font-semibold">
          {t("opening.title")}
        </p>
        {percent !== null && <span className="font-mono text-[13px] text-muted">{percent} %</span>}
        {canCancel && (
          <button className={`${BUTTON_CLASS.other} ml-auto`} onClick={onCancel}>
            {t("opening.cancel")}
          </button>
        )}
      </div>
      {percent !== null && (
        <div
          role="progressbar"
          aria-label={t("opening.title")}
          aria-valuenow={percent}
          className="mt-3 h-1 overflow-hidden rounded-full bg-raised"
        >
          <div className="h-full bg-accent" style={{ width: `${percent}%` }} />
        </div>
      )}
    </div>
  );
}
