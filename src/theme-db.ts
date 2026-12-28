/** Theme packs in the browser's own storage. The phone keeps them here. On Windows only
 *  the first versions with packs did, and themes.svelte.ts moves them next to the notes. */
import type { ThemePack } from "./theme-pack";

const STORE = "packs";
let opened: Promise<IDBDatabase> | undefined;

const open = () => (opened ??= new Promise<IDBDatabase>((resolve, reject) => {
  const req = indexedDB.open("cozy-pomodoro-themes", 1);
  req.onupgradeneeded = () => { req.result.createObjectStore(STORE, { keyPath: "id" }); };
  req.onsuccess = () => resolve(req.result);
  req.onerror = () => { opened = undefined; reject(req.error); };
}));

async function run<T>(mode: IDBTransactionMode, f: (store: IDBObjectStore) => T): Promise<T> {
  const tx = (await open()).transaction(STORE, mode);
  const result = f(tx.objectStore(STORE));
  await new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = tx.onabort = () => reject(tx.error);
  });
  return result;
}

export const readPacks = async (): Promise<unknown[]> => (await run("readonly", (s) => s.getAll())).result;
export const putPack = async (pack: ThemePack) => { await run("readwrite", (s) => s.put(pack)); };
export const dropPack = async (id: string) => { await run("readwrite", (s) => s.delete(id)); };
export const replacePacks = async (packs: ThemePack[]) => {
  await run("readwrite", (s) => { s.clear(); packs.forEach((p) => s.put(p)); });
};
