import type { ChangedParts } from "./scene";

/** A version of the model, as Rust sends it. */
export interface ModelUpdate extends ChangedParts {
  /** One more than the one of the update before. */
  version: number;
  /** `whole` has every part, and `opened` the ones of another model. */
  kind: "change" | "opened" | "whole";
  can_undo: boolean;
  can_redo: boolean;
  /** Tells whether only the agent can change the model from this version on. */
  is_agent_working: boolean;
}

/** Asks for the whole model and every change after it. Fails if the engine cannot be reached. */
type Connect = (receive: (update: ModelUpdate) => void) => Promise<void>;
type Show = (update: ModelUpdate) => Promise<void>;

interface Waiting {
  version: number;
  done: () => void;
  fail: (cause: Error) => void;
}

/** How long an update can take to arrive after the answer to its request. */
const PATIENCE = 5000;
const NOTHING = -1;

/**
 * Shows every version of the model once and in order, whoever changed it.
 *
 * If one is lost or cannot be shown, it asks for the whole model again.
 */
export class ModelFeed {
  private show: Show | null = null;
  /** Counts the connections, to ignore what arrives through an old one. */
  private connection = 0;
  private received = NOTHING;
  private shown = NOTHING;
  private isShowing = false;
  private next: ModelUpdate[] = [];
  private waiting: Waiting[] = [];

  constructor(private readonly connect: Connect) {}

  /** Starts to follow the model. */
  start(show: Show): void {
    this.show = show;
    this.catchUp();
  }

  /** Stops following the model. What is waiting goes on if it starts again. */
  stop(): void {
    this.show = null;
    this.connection += 1;
    this.next = [];
  }

  /** Waits until a version, or a later one, is on screen. Fails if it cannot be shown. */
  reach(version: number): Promise<void> {
    if (this.shown >= version) return Promise.resolve();
    return new Promise((resolve, reject) => {
      const timer = setInterval(() => {
        if (this.show && this.received < version) this.catchUp();
      }, PATIENCE);
      const end = (act: () => void) => () => {
        clearInterval(timer);
        act();
      };
      this.waiting.push({
        version,
        done: end(resolve),
        fail: (cause) => end(() => reject(cause))(),
      });
    });
  }

  private catchUp(): void {
    const connection = (this.connection += 1);
    this.received = NOTHING;
    this.next = [];
    this.connect((update) => {
      if (connection === this.connection) this.receive(update);
    }).catch((cause: unknown) => {
      if (connection === this.connection) this.fail(Infinity, cause);
    });
  }

  private receive(update: ModelUpdate): void {
    if (update.kind !== "whole" && update.version !== this.received + 1) {
      this.catchUp();
      return;
    }
    this.received = update.version;
    // Nothing before another model is worth showing.
    if (update.kind !== "change") this.next = [];
    this.next.push(update);
    void this.showNext();
  }

  /** One by one, or an older mesh of the same part could arrive last. */
  private async showNext(): Promise<void> {
    if (this.isShowing) return;
    this.isShowing = true;
    for (let update = this.next.shift(); update; update = this.next.shift()) {
      try {
        await this.show?.(update);
        this.shown = update.version;
        this.settle(update.version, ({ done }) => done());
      } catch (cause) {
        this.recover(update, cause);
      }
    }
    this.isShowing = false;
  }

  private recover({ kind, version }: ModelUpdate, cause: unknown): void {
    if (this.next.some((update) => update.kind !== "change")) return;
    if (kind !== "whole") {
      this.catchUp();
      return;
    }
    // Trying again at once could never end, so it waits for the next change.
    this.fail(version, cause);
    this.received = NOTHING;
    this.next = [];
  }

  private fail(version: number, cause: unknown): void {
    const error = cause instanceof Error ? cause : new Error(String(cause));
    this.settle(version, ({ fail }) => fail(error));
  }

  private settle(version: number, end: (waiting: Waiting) => void): void {
    const ended = this.waiting.filter((waiting) => waiting.version <= version);
    this.waiting = this.waiting.filter((waiting) => waiting.version > version);
    ended.forEach(end);
  }
}
