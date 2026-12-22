import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // 5173 is sea_guy's and 5174 le_reader's; all three can run side by side.
  server: { port: 5175, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
});
