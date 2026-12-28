import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig, type Plugin } from "vite";

const here = import.meta.dirname;

/** Adds the icons and a service worker that knows every file of this build. */
const offline: Plugin = {
  name: "offline",
  apply: "build",
  enforce: "post",
  generateBundle: {
    order: "post",
    handler(_, bundle) {
      const all = new Map<string, string | Uint8Array>();
      for (const name of readdirSync(`${here}/static`)) {
        const source = readFileSync(`${here}/static/${name}`);
        this.emitFile({ type: "asset", fileName: name, source });
        all.set(name, source);
      }
      for (const name of readdirSync(`${here}/../public/scenes`)) all.set(`scenes/${name}`, readFileSync(`${here}/../public/scenes/${name}`));
      for (const [name, file] of Object.entries(bundle)) all.set(name, file.type === "chunk" ? file.code : file.source);
      const names = [...all.keys()].sort();
      const hash = createHash("sha256");
      const worker = readFileSync(`${here}/sw.js`, "utf8");
      hash.update(worker);
      for (const name of names) hash.update(name).update(all.get(name)!);
      this.emitFile({
        type: "asset", fileName: "sw.js",
        source: worker.replace("__FILES__", JSON.stringify(names.map((n) => `./${n}`))).replace("__VERSION__", hash.digest("hex").slice(0, 12)),
      });
    },
  },
};

export default defineConfig({
  root: here,
  base: "./",
  publicDir: "../public",
  plugins: [svelte({ configFile: false }), offline],
  resolve: { alias: { "@tauri-apps/api/core": `${here}/tauri/core.ts`, "@tauri-apps/api/event": `${here}/tauri/event.ts` } },
  server: { port: 1421, strictPort: true, fs: { allow: [".."] } },
  build: { outDir: "../dist-web", emptyOutDir: true, target: "safari16.4" },
});
