import { Check, FileDown } from "lucide-react";
import { useRef, useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import { ErrorNotice } from "../layout/ErrorNotice";
import { readNumber, savePreference } from "../preferences";
import { HeightHandle } from "./HeightHandle";
import { IDEAS } from "./ideas";
import { MessageInput } from "./MessageInput";
import { MessageLog } from "./MessageLog";
import { useChat } from "./useChat";
import { useSaveConversation } from "./useSaveConversation";

const HEIGHT_PREFERENCE = "chatHeight";
const MIN_HEIGHT = 40;
/** Before the first message, there is little to read. */
const EMPTY_HEIGHT = 72;
const HEIGHT = 180;
/** What is left to the model, as the least height of its panel says. */
const MIN_VIEWPORT = 200;

/** The conversation with the agent, below the model. */
export function ChatPanel({
  projectName,
  selectedId,
  isConnected,
  isEmpty,
  canUndo,
  onConnect,
}: {
  projectName: string;
  selectedId: string | null;
  /** Tells whether there is a model to talk to. */
  isConnected: boolean;
  /** Tells whether the project has no parts. */
  isEmpty: boolean;
  canUndo: boolean;
  onConnect: () => void;
}) {
  const { language, t } = useI18n();
  const chat = useChat();
  const saving = useSaveConversation(projectName);
  const [text, setText] = useState("");
  const [isFresh, setIsFresh] = useState(true);
  const [chosenHeight, setChosenHeight] = useState(() => readNumber(HEIGHT_PREFERENCE));
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  const panelRef = useRef<HTMLElement>(null);

  const { messages, isWorking } = chat;
  const height = chosenHeight ?? (messages.length > 0 || isEmpty ? HEIGHT : EMPTY_HEIGHT);

  const pickHeight = (next: number | null) => {
    setChosenHeight(next);
    savePreference(HEIGHT_PREFERENCE, next === null ? "" : String(next));
  };
  const findMaxHeight = () => {
    const panel = panelRef.current;
    const room = panel?.closest("main")?.clientHeight ?? 0;
    const log = panel?.querySelector("[role=log]")?.clientHeight ?? 0;
    return room - MIN_VIEWPORT - (panel?.offsetHeight ?? 0) + log;
  };

  const write = (next: string) => {
    setText(next);
    setIsFresh(false);
  };
  const send = async (request: string, selectedPart: string | null) => {
    if (request.trim() === "") return;
    fieldRef.current?.focus();
    if (!isConnected) {
      write(request);
      onConnect();
      return;
    }
    if (!(await chat.send(request, selectedPart))) return;
    // What was written while it was sent is for the next one.
    setText((current) => (current === request ? "" : current));
    setIsFresh(true);
  };

  return (
    <section
      ref={panelRef}
      aria-label={t("chat.label")}
      className="relative flex min-h-0 flex-col border-t border-line bg-panel"
    >
      <HeightHandle
        height={height}
        min={MIN_HEIGHT}
        findMax={findMaxHeight}
        onChange={pickHeight}
        onReset={() => pickHeight(null)}
      />
      <MessageLog
        chat={chat}
        height={height}
        canUndo={canUndo}
        onRetry={(message) => void send(message.text, message.selected_part)}
      >
        {!isConnected && <p className="text-muted">{t("chat.connectHint")}</p>}
        {isEmpty ? (
          <div className="grid gap-2">
            <p className="text-muted">{t("chat.ideas")}</p>
            <div className="flex flex-wrap gap-2">
              {IDEAS[language].map((idea) => (
                <button
                  key={idea}
                  className="min-h-10 rounded-lg border border-line px-3 py-1 text-left hover:bg-raised"
                  onClick={() => void send(idea, null)}
                >
                  {idea}
                </button>
              ))}
            </div>
          </div>
        ) : (
          isConnected && <p className="text-muted">{t("chat.hint")}</p>
        )}
      </MessageLog>
      {messages.some(({ answer }) => answer) && (
        <button
          aria-label={t("chat.save")}
          title={t("chat.save")}
          className="absolute top-3 right-3 grid size-11 place-items-center rounded-lg text-muted hover:bg-raised hover:text-text"
          onClick={() => void saving.save()}
        >
          {saving.isSaved ? (
            <Check size={18} className="text-accent" aria-hidden="true" />
          ) : (
            <FileDown size={18} aria-hidden="true" />
          )}
        </button>
      )}
      {saving.isSaved && (
        <p role="status" className="px-4 text-[13px] text-muted">
          {t("chat.saved")}
        </p>
      )}
      {saving.error && (
        <div className="px-4 pb-2">
          <ErrorNotice error={saving.error} />
        </div>
      )}
      <MessageInput
        fieldRef={fieldRef}
        text={text}
        isFresh={isFresh}
        isConnected={isConnected}
        isWorking={isWorking}
        isCancelling={chat.isCancelling}
        onChange={write}
        onSend={() => void send(text, selectedId)}
        onCancel={chat.cancel}
        onConnect={onConnect}
      />
    </section>
  );
}
