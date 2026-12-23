import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Port fixe : Tauri pointe dessus en développement.
const DEV_PORT = 1420;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: DEV_PORT,
    strictPort: true,
    watch: {
      // Rust est recompilé par cargo, pas par Vite.
      ignored: ["**/src-tauri/**"],
    },
  },
});
