import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { readProblem, type ConnectionDraft, type ConnectionProblem } from "./useConnections";

/** What a server answered, or why it did not. */
export type Answer<T> = { value: T } | { problem: ConnectionProblem };

export interface Question<T> {
  answer: Answer<T> | null;
  isWaiting: boolean;
  ask: (draft: ConnectionDraft) => void;
  /** Stops waiting, and forgets the answer. */
  forget: () => void;
}

/** Asks a server something about a draft. Only the last answer counts. */
export function useServer<T>(command: "list_models" | "test_connection"): Question<T> {
  const [answer, setAnswer] = useState<Answer<T> | null>(null);
  const [isWaiting, setIsWaiting] = useState(false);
  const waiting = useRef<symbol | null>(null);

  const stop = useCallback(() => {
    if (!waiting.current) return;
    waiting.current = null;
    invoke("stop_asking").catch(console.error);
  }, []);

  const ask = useCallback(
    (draft: ConnectionDraft) => {
      const question = Symbol(command);
      waiting.current = question;
      setAnswer(null);
      setIsWaiting(true);
      const finish = (next: Answer<T> | null) => {
        if (waiting.current !== question) return;
        waiting.current = null;
        setIsWaiting(false);
        setAnswer(next);
      };
      invoke<T>(command, { draft }).then(
        (value) => finish({ value }),
        (cause: unknown) => {
          const problem = readProblem(cause);
          // Another question took its place.
          finish(problem.code === "check_cancelled" ? null : { problem });
        },
      );
    },
    [command],
  );

  const forget = useCallback(() => {
    stop();
    setIsWaiting(false);
    setAnswer(null);
  }, [stop]);

  // Closing the window must not leave a test spending tokens.
  useEffect(() => stop, [stop]);

  return { answer, isWaiting, ask, forget };
}
