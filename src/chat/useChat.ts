import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { readProblem, type ProblemCode } from "../connection/useConnections";

/** Why a request did not finish, as Rust calls it. */
export type ChatProblemCode =
  | Exclude<ProblemCode, "check_cancelled">
  | "step_limit"
  | "failure_limit"
  | "token_limit"
  | "interrupted"
  | "agent_working";

export interface ChatProblem {
  code: ChatProblemCode;
  detail: string;
}

/** Something in the model that is probably a mistake. */
export interface ChatWarning {
  type: "floating" | "overlap" | "incomplete";
  /** The names of the parts. In `overlap`, the hidden one goes first. */
  parts: string[];
}

/** How a request ended. */
export interface ChatAnswer {
  reply: string;
  is_cancelled: boolean;
  problem: ChatProblem | null;
  /** The names of the parts that changed in the model. */
  changes: { changed: string[]; deleted: string[] };
  warnings: ChatWarning[];
  /** Null if the server did not say it. */
  tokens: number | null;
  /** Tells whether the last answer was cut, so it used more than `tokens`. */
  are_tokens_cut: boolean;
}

/** A request of the user. */
export interface ChatMessage {
  id: number;
  text: string;
  selected_part: string | null;
  /** Null while the agent works on it. */
  answer: ChatAnswer | null;
}

export interface ChatActivity {
  kind:
    | "thinking"
    | "writing"
    | "retrying"
    | "looking"
    | "building"
    | "changing"
    | "painting"
    | "moving"
    | "deleting";
  part: string | null;
}

/** What the agent is doing, and what it wrote until now. */
export interface LiveAnswer {
  activity: ChatActivity | null;
  text: string;
}

/** What Rust sends. `whole` arrives when a request starts or ends. */
type ChatUpdate =
  | { kind: "whole"; messages: ChatMessage[]; is_working: boolean; live: LiveAnswer }
  | { kind: "live"; live: LiveAnswer };

export interface Chat {
  messages: ChatMessage[];
  isWorking: boolean;
  isCancelling: boolean;
  live: LiveAnswer;
  /** Why the last message could not be sent. */
  problem: ChatProblem | null;
  /** Sends a request. Tells whether the agent took it. */
  send: (text: string, selectedPart: string | null) => Promise<boolean>;
  cancel: () => void;
}

const NOTHING: LiveAnswer = { activity: null, text: "" };

/** Follows the conversation, which Rust keeps. */
export function useChat(): Chat {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [isWorking, setIsWorking] = useState(false);
  const [isCancelling, setIsCancelling] = useState(false);
  const [live, setLive] = useState(NOTHING);
  const [problem, setProblem] = useState<ChatProblem | null>(null);
  const isSending = useRef(false);

  const fail = useCallback((cause: unknown) => setProblem(readProblem(cause) as ChatProblem), []);

  useEffect(() => {
    const updates = new Channel<ChatUpdate>((update) => {
      setLive(update.live);
      if (update.kind === "live") return;
      setMessages(update.messages);
      setIsWorking(update.is_working);
    });
    invoke("watch_chat", { updates }).catch(fail);
  }, [fail]);

  const actions = useMemo(
    () => ({
      send: async (text: string, selectedPart: string | null) => {
        // A key that is held would send it many times.
        if (isSending.current) return false;
        isSending.current = true;
        setProblem(null);
        try {
          await invoke("send_message", { text, selectedPart });
          return true;
        } catch (cause) {
          fail(cause);
          return false;
        } finally {
          isSending.current = false;
        }
      },
      cancel: () => {
        setIsCancelling(true);
        invoke("cancel_message")
          .catch(fail)
          .finally(() => setIsCancelling(false));
      },
    }),
    [fail],
  );
  return { messages, isWorking, isCancelling, live, problem, ...actions };
}
