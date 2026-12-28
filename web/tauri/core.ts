/** Stands in for "@tauri-apps/api/core", so the screens of the Windows app work here unchanged. */
import { commands } from "../backend";

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const run = commands[command];
  if (!run) throw new Error(`No command "${command}" on the phone`);
  return await run(args) as T;
}
