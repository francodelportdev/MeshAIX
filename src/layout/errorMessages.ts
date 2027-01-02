import type { MessageKey } from "../i18n/languages";
import type { SceneError } from "../viewer/useScene";

/** What to tell the user about each kind of failure. */
export const ERROR_MESSAGES: Record<SceneError["code"], MessageKey> = {
  not_opened: "error.open",
  invalid_request: "error.change",
  invalid_shape: "error.change",
  invalid_name: "error.name",
  unknown_part: "error.unknownPart",
  too_large: "error.tooLarge",
  cancelled: "error.cancelled",
  agent_working: "error.agentWorking",
  engine_stopped: "error.engine",
  not_a_project: "error.notAProject",
  newer_version: "error.newerVersion",
  damaged_file: "error.damagedFile",
  invalid_project: "error.invalidProject",
  too_large_file: "error.tooLargeFile",
  missing_file: "error.missingFile",
  changed_file: "error.changedFile",
  missing_folder: "error.missingFolder",
  no_permission: "error.noPermission",
  disk_full: "error.diskFull",
  not_read: "error.notRead",
  not_written: "error.notWritten",
};
