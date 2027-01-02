import { useCallback, useEffect, useLayoutEffect, type RefObject } from "react";
import { useI18n } from "../i18n/I18nContext";

const MAX_HEIGHT = 144;
const BUTTON = "h-12 shrink-0 rounded-lg px-5 font-semibold";

/** Where the user writes. Its button sends, cancels or connects a model. */
export function MessageInput({
  fieldRef,
  text,
  isFresh,
  isConnected,
  isWorking,
  isCancelling,
  onChange,
  onSend,
  onCancel,
  onConnect,
}: {
  fieldRef: RefObject<HTMLTextAreaElement | null>;
  text: string;
  /** Tells whether nothing was written since the last message. */
  isFresh: boolean;
  isConnected: boolean;
  isWorking: boolean;
  isCancelling: boolean;
  onChange: (text: string) => void;
  onSend: () => void;
  onCancel: () => void;
  onConnect: () => void;
}) {
  const { t } = useI18n();

  const fitText = useCallback(() => {
    const field = fieldRef.current;
    if (!field) return;
    field.style.height = "auto";
    // The border is not part of what it measures.
    field.style.height = `${Math.min(field.scrollHeight + 2, MAX_HEIGHT)}px`;
  }, [fieldRef]);

  useLayoutEffect(fitText, [fitText, text]);

  useEffect(() => {
    const field = fieldRef.current;
    if (!field) return;
    // With another width, as when its button changes, the same text takes other lines.
    const observer = new ResizeObserver(fitText);
    observer.observe(field);
    return () => observer.disconnect();
  }, [fieldRef, fitText]);

  const renderButton = () => {
    if (isWorking) {
      return (
        <button
          key="cancel"
          aria-disabled={isCancelling}
          className={`${BUTTON} border border-line hover:bg-raised aria-disabled:opacity-60`}
          onClick={({ detail }) => {
            // The second click of a double one on Send lands here.
            if (!isCancelling && detail < 2) onCancel();
          }}
        >
          {t(isCancelling ? "chat.cancelling" : "chat.cancel")}
        </button>
      );
    }
    if (!isConnected) {
      return (
        <button
          key="connect"
          aria-haspopup="dialog"
          className={`${BUTTON} bg-accent text-on-accent`}
          onClick={onConnect}
        >
          {t("connection.connect")}
        </button>
      );
    }
    return (
      <button
        key="send"
        aria-disabled={text.trim() === ""}
        className={`${BUTTON} bg-accent text-on-accent aria-disabled:opacity-60`}
        onClick={onSend}
      >
        {t("chat.send")}
      </button>
    );
  };

  return (
    <div className="flex shrink-0 items-end gap-2 px-4 pt-1 pb-3">
      <textarea
        ref={fieldRef}
        rows={1}
        aria-label={t("chat.input")}
        placeholder={t("chat.placeholder")}
        value={text}
        // So Ctrl+Z undoes what was just asked, instead of writing it again.
        data-undoes-model={isFresh || undefined}
        className="min-h-12 min-w-0 flex-1 resize-none rounded-[10px] border border-line bg-bg px-3 py-[11px] text-base leading-6 placeholder:text-muted"
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          // With an input method, such as a Japanese one, Enter ends a word.
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          if (!event.repeat && !isWorking) onSend();
        }}
      />
      {renderButton()}
    </div>
  );
}
