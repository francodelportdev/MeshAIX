import { invoke, isTauri } from "@tauri-apps/api/core";

/** Prints a result as JSON, in the terminal or in the browser console. */
export async function printResult(result: object): Promise<void> {
  const report = JSON.stringify(result);
  if (isTauri()) {
    await invoke("print_benchmark_result", { report });
    return;
  }
  console.info(report);
}
