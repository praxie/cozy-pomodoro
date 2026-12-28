/** Stands in for "@tauri-apps/api/event". */
type Handler = (event: { payload: any }) => void;
const handlers = new Map<string, Set<Handler>>();

export async function listen<T>(name: string, handler: (event: { payload: T }) => void) {
  if (!handlers.has(name)) handlers.set(name, new Set());
  handlers.get(name)!.add(handler);
  return () => { handlers.get(name)!.delete(handler); };
}
export function emit(name: string, payload?: unknown) { handlers.get(name)?.forEach((h) => h({ payload })); }
