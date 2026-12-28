import assert from "node:assert/strict";
import { createDecipheriv, createECDH, hkdfSync, webcrypto } from "node:crypto";
import test from "node:test";
import { authorization, decode, encode, newKeys, seal } from "./push.js";

test("the phone can open the message", async () => {
  const phone = createECDH("prime256v1");
  phone.generateKeys();
  const auth = webcrypto.getRandomValues(new Uint8Array(16));
  const body = Buffer.from(await seal("nap", { p256dh: encode(phone.getPublicKey()), auth: encode(auth) }));
  // Opened the way RFC 8291 says, with other tools than the ones that sealed it.
  const salt = body.subarray(0, 16), server = body.subarray(21, 86), sealed = body.subarray(86);
  assert.deepEqual([body.readUInt32BE(16), body[20]], [4096, 65]);
  const secret = hkdfSync("sha256", phone.computeSecret(server), auth, Buffer.concat([Buffer.from("WebPush: info\0"), phone.getPublicKey(), server]), 32);
  const key = Buffer.from(hkdfSync("sha256", secret, salt, "Content-Encoding: aes128gcm\0", 16));
  const nonce = Buffer.from(hkdfSync("sha256", secret, salt, "Content-Encoding: nonce\0", 12));
  const open = createDecipheriv("aes-128-gcm", key, nonce);
  open.setAuthTag(sealed.subarray(-16));
  assert.deepEqual(Buffer.concat([open.update(sealed.subarray(0, -16)), open.final()]), Buffer.from("nap\x02"));
});

test("the server signs who it is", async () => {
  const keys = await newKeys();
  assert.equal(decode(keys.public).length, 65);
  const header = await authorization(keys, "https://web.push.apple.com/abc", "https://example.com", 1_000_000);
  const [, head, claims, signature, key] = header.match(/^vapid t=([\w-]+)\.([\w-]+)\.([\w-]+), k=([\w-]+)$/);
  assert.equal(key, keys.public);
  assert.deepEqual(JSON.parse(Buffer.from(claims, "base64url")), { aud: "https://web.push.apple.com", exp: 4600, sub: "https://example.com" });
  const check = await webcrypto.subtle.importKey("raw", decode(key), { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]);
  assert.ok(await webcrypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, check, decode(signature), Buffer.from(`${head}.${claims}`)));
});
