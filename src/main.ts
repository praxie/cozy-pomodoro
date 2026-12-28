import "@fontsource/fredoka/500.css";
import "@fontsource/fredoka/600.css";
import "./app.css";
import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.svelte";
import { followLook } from "./look.svelte";
import Mini from "./Mini.svelte";
import Note from "./Note.svelte";
import { loadThemes } from "./themes.svelte";

// The browser menu (Save image as, Reload...) makes no sense in an app.
addEventListener("contextmenu", (e) => e.preventDefault());

await Promise.all([
  followLook().catch((e) => console.error("look", e)),
  loadThemes().catch((e) => console.error("themes", e)),
]);
const views: Record<string, typeof App | typeof Mini | typeof Note> = { main: App, mini: Mini, note: Note };
mount(views[getCurrentWindow().label], { target: document.getElementById("app")! });
