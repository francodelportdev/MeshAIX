import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import { findDestination, type Destination } from "./services";

const NOTES: Record<Destination["to"], MessageKey> = {
  host: "connection.sentTo",
  nobody: "connection.sentNowhere",
  ollama: "connection.sentToCloud",
  unknown: "connection.sentUnknown",
};

/** Says what is sent and who gets it. */
export function PrivacyNote({ address, model }: { address: string; model: string }) {
  const { t } = useI18n();
  const destination = findDestination(address, model);
  const host = destination.to === "host" ? destination.host : "";
  return (
    <p role="status" className="rounded-lg bg-accent-soft p-3 text-[13px] break-words">
      {t(NOTES[destination.to]).replace("{host}", () => host)}
    </p>
  );
}
