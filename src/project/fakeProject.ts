import { vi } from "vitest";
import type { Project } from "./useProject";

/** A project for the tests of the parts of the interface that only show it. */
export function fakeProject(changes: Partial<Project> = {}): Project {
  return {
    name: "Boat",
    status: { name: "Boat", has_file: false, kept: "untouched", problem: null, recent: [] },
    error: null,
    isProblemShown: false,
    showProblem: vi.fn(),
    leaving: null,
    interrupting: null,
    draft: null,
    recoverDraft: vi.fn(),
    discardDraft: vi.fn(),
    postponeDraft: vi.fn(),
    create: vi.fn(),
    open: vi.fn(),
    openRecent: vi.fn(),
    openExample: vi.fn(),
    save: vi.fn(),
    saveAs: vi.fn(),
    replaceFile: vi.fn(),
    ...changes,
  };
}
