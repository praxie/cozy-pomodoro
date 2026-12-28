/** A locked iPhone stops the page, so a small server (server/worker.js) sends the alert at the right time.
 *  It only learns when to ring and which of the ready-made messages to show. */
const SERVER = (import.meta.env.VITE_PUSH_URL as string | undefined)?.replace(/\/$/, "");
/** With the app open the alert is called off when the block ends. This is the time it has to do so. */
const MARGIN_MS = 3000;

export type Message = "break" | "nap" | "read";
export const alertsPossible = !!SERVER && "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;

const id = () => {
  let own = localStorage.getItem("alert-id");
  if (!own) localStorage.setItem("alert-id", own = crypto.randomUUID());
  return own;
};
const bytes = (text: string) => Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
const same = (a: ArrayBuffer | null | undefined, b: Uint8Array) => !!a && a.byteLength === b.length && new Uint8Array(a).every((v, i) => v === b[i]);

async function ask(path: string, init?: RequestInit) {
  const answer = await fetch(SERVER + path, { ...init, signal: AbortSignal.timeout(10_000) });
  if (!answer.ok) throw new Error(`alerts: ${answer.status}`);
  return answer;
}

/** Must be called from a touch the first time, because it asks for permission. */
export async function turnOn(): Promise<void> {
  if (await Notification.requestPermission() !== "granted") throw "denied";
  await subscription();
}

async function subscription() {
  const worker = await navigator.serviceWorker.ready;
  const key = bytes(await (await ask("/key")).text());
  const old = await worker.pushManager.getSubscription();
  if (old && same(old.options.applicationServerKey, key)) return old;
  await old?.unsubscribe();
  return worker.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key });
}

// One at a time and in order, so that a quick pause and resume ends up right.
let queue: Promise<unknown> = Promise.resolve();
const next = <T>(f: () => Promise<T>) => { const run = queue.then(f, f); queue = run.catch(() => {}); return run; };

export const schedule = (at: number, message: Message) => next(async () => {
  if (Notification.permission !== "granted") throw "denied";
  const { endpoint, keys } = (await subscription()).toJSON();
  await ask(`/alerts/${id()}`, {
    method: "PUT", headers: { "content-type": "application/json" },
    body: JSON.stringify({ at: at + MARGIN_MS, message, endpoint, keys }),
  });
});
export const cancel = () => next(() => ask(`/alerts/${id()}`, { method: "DELETE", keepalive: true }));
