// Web Push by hand: who sends it (VAPID, RFC 8292) and a sealed message (RFC 8291), with the crypto of the browser.
const text = new TextEncoder();
const P256 = { name: "ECDH", namedCurve: "P-256" };
const SIGN = { name: "ECDSA", namedCurve: "P-256" };

export const encode = (bytes) => btoa(String.fromCharCode(...new Uint8Array(bytes))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
export const decode = (s) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
const join = (...parts) => new Uint8Array(parts.flatMap((p) => [...new Uint8Array(p)]));

/** A new identity for the server: the private key, and the public one that phones subscribe with. */
export async function newKeys() {
  const pair = await crypto.subtle.generateKey(SIGN, true, ["sign", "verify"]);
  return {
    private: await crypto.subtle.exportKey("jwk", pair.privateKey),
    public: encode(await crypto.subtle.exportKey("raw", pair.publicKey)),
  };
}

export async function authorization(keys, endpoint, contact, now = Date.now()) {
  const key = await crypto.subtle.importKey("jwk", keys.private, SIGN, false, ["sign"]);
  const part = (o) => encode(text.encode(JSON.stringify(o)));
  const claim = `${part({ typ: "JWT", alg: "ES256" })}.${part({ aud: new URL(endpoint).origin, exp: Math.floor(now / 1000) + 3600, sub: contact })}`;
  const signature = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, key, text.encode(claim));
  return `vapid t=${claim}.${encode(signature)}, k=${keys.public}`;
}

async function derive(secret, salt, info, length) {
  const key = await crypto.subtle.importKey("raw", secret, "HKDF", false, ["deriveBits"]);
  return crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt, info }, key, length * 8);
}

/** Only the phone with these keys can open it. */
export async function seal(message, { p256dh, auth }) {
  const theirs = decode(p256dh);
  const pair = await crypto.subtle.generateKey(P256, true, ["deriveBits"]);
  const ours = await crypto.subtle.exportKey("raw", pair.publicKey);
  const shared = await crypto.subtle.deriveBits({ name: "ECDH", public: await crypto.subtle.importKey("raw", theirs, P256, false, []) }, pair.privateKey, 256);
  const secret = await derive(shared, decode(auth), join(text.encode("WebPush: info\0"), theirs, ours), 32);
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const key = await crypto.subtle.importKey("raw", await derive(secret, salt, text.encode("Content-Encoding: aes128gcm\0"), 16), "AES-GCM", false, ["encrypt"]);
  const iv = await derive(secret, salt, text.encode("Content-Encoding: nonce\0"), 12);
  // 2 marks the last piece.
  const sealed = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, join(text.encode(message), [2]));
  return join(salt, [0, 0, 16, 0], [65], ours, sealed);
}
