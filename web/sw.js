// Keeps the whole app on the phone, so it opens without internet, and shows the alerts.
// The build fills in FILES and VERSION.
const FILES = __FILES__;
const CACHE = "app-__VERSION__";

self.addEventListener("install", (e) => {
  self.skipWaiting();
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FILES.map((f) => new Request(f, { cache: "reload" })))));
});
self.addEventListener("activate", (e) => {
  e.waitUntil(caches.keys()
    .then((all) => Promise.all(all.filter((k) => k.startsWith("app-") && k !== CACHE).map((k) => caches.delete(k))))
    .then(() => self.clients.claim()));
});
self.addEventListener("fetch", (e) => {
  if (e.request.method !== "GET" || !e.request.url.startsWith(self.registration.scope)) return;
  const wanted = e.request.mode === "navigate" ? "./index.html" : e.request;
  e.respondWith(caches.open(CACHE).then((c) => c.match(wanted, { ignoreSearch: true })).then((found) => found ?? fetch(e.request)));
});

const MESSAGES = {
  break: ["All done, no rush!", "Finish your page, then take a break."],
  nap: ["All done, no rush!", "You've earned a long rest."],
  read: ["Break's over", "Your book is waiting, whenever you're ready."],
};
self.addEventListener("push", (e) => {
  const [title, body] = MESSAGES[e.data?.text()] ?? ["Time's up", "Whenever you're ready."];
  e.waitUntil(self.registration.showNotification(title, { body, icon: "./icon-180.png", tag: "timer" }));
});
self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  e.waitUntil(self.clients.matchAll({ type: "window", includeUncontrolled: true })
    .then((open) => open.length ? open[0].focus() : self.clients.openWindow("./index.html")));
});
