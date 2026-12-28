import type { Disk, Note } from "./history";
import type { Ended } from "./timer";

const finished = (tx: IDBTransaction) => new Promise<void>((done, fail) => {
  tx.oncomplete = () => done();
  tx.onerror = tx.onabort = () => fail(tx.error);
});

export async function openDisk(): Promise<Disk> {
  const db = await new Promise<IDBDatabase>((done, fail) => {
    const ask = indexedDB.open("cozy-pomodoro", 1);
    ask.onupgradeneeded = () => {
      ask.result.createObjectStore("notes", { keyPath: "day" });
      ask.result.createObjectStore("sessions", { keyPath: "started" });
    };
    ask.onsuccess = () => done(ask.result);
    ask.onerror = () => fail(ask.error);
  });
  const write = (f: (notes: IDBObjectStore, sessions: IDBObjectStore) => void) => {
    const tx = db.transaction(["notes", "sessions"], "readwrite");
    f(tx.objectStore("notes"), tx.objectStore("sessions"));
    return finished(tx);
  };
  return {
    async load() {
      const tx = db.transaction(["notes", "sessions"]);
      const notes = tx.objectStore("notes").getAll() as IDBRequest<Note[]>;
      const sessions = tx.objectStore("sessions").getAll() as IDBRequest<Ended[]>;
      await finished(tx);
      return { notes: notes.result, sessions: sessions.result };
    },
    putNote: (note) => write((n) => n.put(note)),
    dropNote: (day) => write((n) => n.delete(day)),
    putSessions: (all) => write((_, s) => all.forEach((e) => s.put(e))),
    replace: (notes, all) => write((n, s) => {
      n.clear(); s.clear();
      notes.forEach((x) => n.put(x)); all.forEach((x) => s.put(x));
    }),
  };
}
