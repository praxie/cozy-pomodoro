// Sends one alert to a phone when its block ends. It keeps the time, which ready-made message to show and
// the address of the phone, and forgets them once sent. Notes and history never come here.
import { DurableObject } from "cloudflare:workers";
import { authorization, newKeys, seal } from "./push.js";

const LONGEST_MS = 4 * 3600_000;
/** Real push services only, so nobody can use this to call other sites. */
const SERVICES = [/^web\.push\.apple\.com$/, /\.push\.apple\.com$/, /^fcm\.googleapis\.com$/, /\.push\.services\.mozilla\.com$/];

/** What is wrong with an alert, or null. */
export function problem({ at, message, endpoint, keys }, now) {
  if (!Number.isFinite(at) || at < now - 60_000 || at > now + LONGEST_MS) return "at";
  if (!["break", "nap", "read"].includes(message)) return "message";
  if (typeof endpoint !== "string" || endpoint.length > 2000 || !URL.canParse(endpoint)) return "endpoint";
  const { protocol, hostname } = new URL(endpoint);
  if (protocol !== "https:" || !SERVICES.some((s) => s.test(hostname))) return "endpoint";
  if (!/^[\w-]{87}$/.test(keys?.p256dh) || !/^[\w-]{22}$/.test(keys?.auth)) return "keys";
  return null;
}

export class Alerts extends DurableObject {
  /** Made the first time and kept for good: phones only accept alerts from the key they know. */
  async keys() {
    return this.ctx.blockConcurrencyWhile(async () => {
      let keys = await this.ctx.storage.get("keys");
      if (!keys) await this.ctx.storage.put("keys", keys = await newKeys());
      return keys;
    });
  }
  /** One alert per phone: a new one takes the place of the last. */
  async schedule(alert) {
    await this.ctx.storage.put("alert", alert);
    await this.ctx.storage.setAlarm(alert.at);
  }
  async cancel() {
    await this.ctx.storage.deleteAlarm();
    await this.ctx.storage.deleteAll();
  }
  async alarm() {
    const alert = await this.ctx.storage.get("alert");
    if (!alert) return;
    const keys = await this.env.ALERTS.getByName("keys").keys();
    const answer = await fetch(alert.endpoint, {
      method: "POST",
      headers: {
        authorization: await authorization(keys, alert.endpoint, this.env.CONTACT),
        "content-type": "application/octet-stream", "content-encoding": "aes128gcm",
        // Useless when it is late, and it must wake the phone.
        ttl: "600", urgency: "high", topic: "timer",
      },
      body: await seal(alert.message, alert.keys),
    });
    // Cloudflare tries again when this throws. A refusal will not get better by insisting.
    if (answer.status >= 500 || answer.status === 429) throw new Error(`push service: ${answer.status}`);
    if (!answer.ok) console.error("refused", answer.status, await answer.text());
    // A new alert may have arrived in the meantime.
    if ((await this.ctx.storage.get("alert"))?.at === alert.at) await this.ctx.storage.delete("alert");
  }
}

export default {
  async fetch(request, env) {
    const origin = request.headers.get("origin");
    const headers = {
      "access-control-allow-origin": env.ORIGIN, "access-control-allow-methods": "GET, PUT, DELETE",
      "access-control-allow-headers": "content-type", "access-control-max-age": "86400", vary: "origin",
    };
    const say = (status, body = null) => new Response(body, { status, headers });
    if (origin !== env.ORIGIN) return say(403);
    if (request.method === "OPTIONS") return say(204);
    const { pathname } = new URL(request.url);
    if (request.method === "GET" && pathname === "/key") return say(200, (await env.ALERTS.getByName("keys").keys()).public);

    const id = pathname.match(/^\/alerts\/([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$/)?.[1];
    if (!id) return say(404);
    const phone = env.ALERTS.getByName(id);
    if (request.method === "DELETE") { await phone.cancel(); return say(204); }
    if (request.method !== "PUT") return say(405);
    const text = await request.text();
    if (text.length > 5000) return say(413);
    let alert;
    try { alert = JSON.parse(text); } catch { return say(400); }
    const wrong = problem(alert ?? {}, Date.now());
    if (wrong) return say(400, wrong);
    const { at, message, endpoint, keys } = alert;
    await phone.schedule({ at, message, endpoint, keys: { p256dh: keys.p256dh, auth: keys.auth } });
    return say(204);
  },
};
