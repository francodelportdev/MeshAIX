import { useEffect, useRef, useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import { TextField } from "./TextField";

const LINK_CLASS = "rounded text-accent hover:underline";

/** Asks for a key, or tells where the saved one is, which is never shown. */
export function KeyField({
  value,
  place,
  isOptional,
  isMoved,
  onChange,
  onDelete,
}: {
  value: string;
  /** Where the saved key is, if it works for this address. */
  place: "none" | "keychain" | "session";
  isOptional: boolean;
  /** Tells whether the saved key is of another address. */
  isMoved: boolean;
  onChange: (key: string) => void;
  /** Tells whether it was deleted. */
  onDelete: () => Promise<boolean>;
}) {
  const { t } = useI18n();
  const [isReplacing, setIsReplacing] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const isDeleting = useRef(false);
  useEffect(() => {
    // The button that had the focus is not there anymore.
    if (isDeleting.current) field.current?.focus();
    isDeleting.current = false;
  }, [place]);
  const deleteKey = async () => {
    isDeleting.current = true;
    if (!(await onDelete())) isDeleting.current = false;
  };
  const label = t(isOptional ? "connection.optionalKey" : "connection.key");
  if (place !== "none" && !isReplacing) {
    return (
      <div role="group" aria-label={label} className="grid gap-1.5">
        <p className="font-semibold">{label}</p>
        <div className="flex min-h-10 flex-wrap items-center gap-x-4 gap-y-1">
          <span className="mr-auto text-muted">
            {t(place === "keychain" ? "connection.keyInKeychain" : "connection.keyInSession")}
          </span>
          <button type="button" className={LINK_CLASS} onClick={() => setIsReplacing(true)}>
            {t("connection.replaceKey")}
          </button>
          <button
            type="button"
            className={`${LINK_CLASS} text-danger`}
            onClick={() => void deleteKey()}
          >
            {t("connection.deleteKey")}
          </button>
        </div>
      </div>
    );
  }
  const keepOld = () => {
    setIsReplacing(false);
    onChange("");
  };
  return (
    <div className="grid gap-1.5">
      <TextField
        ref={field}
        label={label}
        type="password"
        value={value}
        placeholder={t("connection.keyHint")}
        note={isMoved ? t("connection.keyMoved") : undefined}
        autoFocus={isReplacing}
        onChange={(event) => onChange(event.target.value)}
      />
      {place !== "none" && (
        <button type="button" className={`${LINK_CLASS} justify-self-start`} onClick={keepOld}>
          {t("connection.keepKey")}
        </button>
      )}
    </div>
  );
}
