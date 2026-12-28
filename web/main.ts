import "@fontsource/fredoka/500.css";
import "@fontsource/fredoka/600.css";
import "../src/app.css";
import "./web.css";
import { mount } from "svelte";
import { followLook } from "../src/look.svelte";
import { loadThemes } from "../src/themes.svelte";
import App from "./App.svelte";
import { start } from "./backend";
import Install from "./Install.svelte";

const iphone = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
const installed = matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;
const target = document.getElementById("app")!;

if ("serviceWorker" in navigator && import.meta.env.PROD) {
  navigator.serviceWorker.register("./sw.js", { updateViaCache: "none" }).then((worker) => {
    document.addEventListener("visibilitychange", () => { if (!document.hidden) worker.update().catch(() => {}); });
  }, (e) => console.error("offline", e));
}

try {
  await start();
  await Promise.all([followLook(), loadThemes()]);
  mount(iphone && !installed ? Install : App, { target });
} catch (e) {
  console.error(e);
  target.textContent = "The app couldn't open. Close it and try again.";
}
