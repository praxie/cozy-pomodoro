import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Mode = "focus" | "short" | "long";
export type Status = "idle" | "running" | "paused" | "finished";
export type Snapshot = {
  mode: Mode; status: Status; remaining: number; overtime: number; completed: number; every: number; next: Mode;
};

export const timer = $state<Snapshot>({
  mode: "focus", status: "idle", remaining: 1500, overtime: 0, completed: 0, every: 4, next: "short",
});

export async function connect() {
  const stop = await listen<Snapshot>("timer", (e) => Object.assign(timer, e.payload));
  Object.assign(timer, await invoke<Snapshot>("snapshot"));
  return stop;
}

export const act = (name: "toggle" | "skip" | "reset" | "toggle_mini") => invoke(name);

export function clock(seconds: number) {
  const m = Math.floor(seconds / 60);
  return `${String(m).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`;
}
