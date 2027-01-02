import type { Language, MessageKey } from "../i18n/languages";
import type { ChatActivity, ChatWarning } from "./useChat";

type Translate = (key: MessageKey) => string;

const MAX_NAMES = 4;

/** Joins some names as people write them, and counts the rest. */
export function listNames(names: string[], language: Language, t: Translate): string {
  const shown = names.length > MAX_NAMES + 1 ? names.slice(0, MAX_NAMES) : names;
  const rest = names.length - shown.length;
  const all = rest > 0 ? [...shown, t("chat.more").replace("{count}", String(rest))] : shown;
  return new Intl.ListFormat(language, { type: "conjunction" }).format(all);
}

/** Says what the agent is doing. */
export function describeActivity({ kind, part }: ChatActivity, t: Translate): string {
  return t(`chat.${kind}`).replace("{part}", () => part ?? t("chat.somePart"));
}

/** Joins the warnings of the engine in one line. Empty if there is none. */
export function describeWarnings(
  warnings: ChatWarning[],
  language: Language,
  t: Translate,
): string {
  const ofType = (type: ChatWarning["type"]) =>
    warnings.filter((warning) => warning.type === type).map(({ parts }) => parts);
  const list = (names: string[]) => listNames([...new Set(names)], language, t);
  const floating = ofType("floating").flat();
  const hidden = ofType("overlap");
  const lines: string[] = [];
  if (floating.length > 0) {
    lines.push(t("warning.floating").replace("{parts}", () => list(floating)));
  }
  if (hidden.length === 1) {
    const [part, other] = hidden[0];
    const line = t("warning.hiddenIn").replace("{part}", () => part);
    lines.push(line.replace("{other}", () => other));
  }
  if (hidden.length > 1) {
    const parts = hidden.map(([part]) => part);
    lines.push(t("warning.hidden").replace("{parts}", () => list(parts)));
  }
  if (ofType("incomplete").length > 0) lines.push(t("warning.incomplete"));
  return lines.join(" ");
}
