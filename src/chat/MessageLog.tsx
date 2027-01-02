import { LoaderCircle } from "lucide-react";
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { useI18n } from "../i18n/I18nContext";
import { AnswerView, ProblemText } from "./AnswerView";
import { describeActivity } from "./plainWords";
import type { Chat, ChatMessage, LiveAnswer } from "./useChat";

/** How far from the end still counts as reading the newest message, in pixels. */
const NEAR = 24;

function Row({ isAgent = false, children }: { isAgent?: boolean; children: ReactNode }) {
  const { t } = useI18n();
  return (
    <div className="grid grid-cols-[3.5rem_1fr]">
      <span className={isAgent ? "font-semibold text-accent" : "text-muted"}>
        {t(isAgent ? "chat.agent" : "chat.you")}
      </span>
      {children}
    </div>
  );
}

function LiveView({ live: { activity, text } }: { live: LiveAnswer }) {
  const { t } = useI18n();
  return (
    <div className="grid min-w-0 gap-1">
      {text && <p className="break-words whitespace-pre-wrap">{text}</p>}
      <p role="status" className="flex items-center gap-2 text-muted">
        <LoaderCircle
          size={14}
          className="shrink-0 text-accent motion-safe:animate-spin"
          aria-hidden="true"
        />
        <span className="min-w-0 truncate">
          {describeActivity(activity ?? { kind: "thinking", part: null }, t)}
        </span>
      </p>
    </div>
  );
}

/** The conversation, with the newest message in view. */
export function MessageLog({
  chat: { messages, live, problem, isWorking },
  height,
  canUndo,
  onRetry,
  children,
}: {
  chat: Chat;
  height: number;
  /** Tells whether there is a step to undo. */
  canUndo: boolean;
  onRetry: (message: ChatMessage) => void;
  /** What to show before the first message. */
  children: ReactNode;
}) {
  const { t } = useI18n();
  const logRef = useRef<HTMLDivElement>(null);
  const isAtEnd = useRef(true);
  const count = useRef(0);

  useLayoutEffect(() => {
    const log = logRef.current;
    // Whoever went back to read stays there, until they ask for something else.
    const isNew = count.current !== messages.length;
    count.current = messages.length;
    if (!log || (!isAtEnd.current && !isNew)) return;
    // Without messages there are only ideas, which are read from the start.
    log.scrollTop = messages.length > 0 ? log.scrollHeight : 0;
  }, [messages, live, problem, height]);

  return (
    <div
      ref={logRef}
      role="log"
      aria-label={t("chat.label")}
      // A screen reader would read every word of an answer as it arrives.
      aria-busy={isWorking}
      tabIndex={0}
      style={{ height }}
      className="grid min-h-10 content-start gap-2 overflow-y-auto py-1 pr-14 pl-4 -outline-offset-2"
      onScroll={({ currentTarget: log }) => {
        isAtEnd.current = log.scrollHeight - log.scrollTop - log.clientHeight < NEAR;
      }}
    >
      {messages.length === 0 && children}
      {messages.map((message, index) => {
        const isLast = index === messages.length - 1;
        return (
          <div key={message.id} className="grid gap-1">
            <Row>
              <p className="min-w-0 break-words whitespace-pre-wrap">{message.text}</p>
            </Row>
            <Row isAgent>
              {message.answer ? (
                <AnswerView
                  answer={message.answer}
                  canUndo={isLast && canUndo}
                  onRetry={isLast ? () => onRetry(message) : undefined}
                />
              ) : (
                <LiveView live={live} />
              )}
            </Row>
          </div>
        );
      })}
      {problem && <ProblemText problem={problem} />}
    </div>
  );
}
