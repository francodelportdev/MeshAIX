import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useState } from "react";

/** Why something about a connection failed, as Rust calls it. */
export type ProblemCode =
  | "wrong_key"
  | "no_balance"
  | "not_allowed"
  | "unknown_model"
  | "no_tools"
  | "server_off"
  | "no_internet"
  | "unreachable"
  | "wrong_address"
  | "invalid_address"
  | "invalid_key"
  | "timed_out"
  | "connection_lost"
  | "busy"
  | "other"
  | "incomplete"
  | "missing_connection"
  | "missing_key"
  | "key_not_deleted"
  | "settings_not_read"
  | "settings_not_written"
  | "engine_stopped";

export interface ConnectionProblem {
  code: ProblemCode | "check_cancelled";
  detail: string;
}

/** How much a model thinks before it answers, as Rust calls it. */
export type ReasoningLevel = "none" | "low" | "high" | "max";

/** A saved connection. The page never gets its key, only where it is. */
export interface SavedConnection {
  id: string;
  name: string;
  address: string;
  model: string;
  /** Null leaves it to the service. */
  reasoning: ReasoningLevel | null;
  key: "none" | "keychain" | "session";
}

interface ConnectionList {
  chosen: string | null;
  connections: SavedConnection[];
}

/** What the user wrote about a connection. */
export interface ConnectionDraft {
  id: string | null;
  name: string;
  address: string;
  model: string;
  reasoning: ReasoningLevel | null;
  /** Null leaves the saved one. */
  key: string | null;
}

export interface Connections {
  saved: SavedConnection[];
  chosen: SavedConnection | undefined;
  problem: ConnectionProblem | null;
  /** Each one tells whether it worked. If not, `problem` says why. */
  save: (draft: ConnectionDraft) => Promise<boolean>;
  choose: (id: string) => Promise<boolean>;
  remove: (id: string) => Promise<boolean>;
  removeKey: (id: string) => Promise<boolean>;
  forgetProblem: () => void;
}

/** Gives the error of a command, also if it is not one that Rust describes. */
export function readProblem(cause: unknown): ConnectionProblem {
  if (typeof cause === "object" && cause !== null && "code" in cause && "detail" in cause) {
    return cause as ConnectionProblem;
  }
  return { code: "engine_stopped", detail: String(cause) };
}

/** Keeps the saved connections, which Rust stores. */
export function useConnections(): Connections {
  const [list, setList] = useState<ConnectionList>({ chosen: null, connections: [] });
  const [problem, setProblem] = useState<ConnectionProblem | null>(null);

  const ask = useCallback(async (command: string, options?: Record<string, unknown>) => {
    setProblem(null);
    try {
      setList(await invoke<ConnectionList>(command, options));
      return true;
    } catch (cause) {
      setProblem(readProblem(cause));
      return false;
    }
  }, []);

  useEffect(() => {
    invoke<ConnectionList>("list_connections").then(setList, (cause: unknown) =>
      setProblem(readProblem(cause)),
    );
  }, []);

  const actions = useMemo(
    () => ({
      save: (draft: ConnectionDraft) => ask("save_connection", { draft }),
      choose: (id: string) => ask("choose_connection", { id }),
      remove: (id: string) => ask("delete_connection", { id }),
      removeKey: (id: string) => ask("delete_key", { id }),
      forgetProblem: () => setProblem(null),
    }),
    [ask],
  );
  return {
    saved: list.connections,
    chosen: list.connections.find(({ id }) => id === list.chosen),
    problem,
    ...actions,
  };
}
