import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "path";
export default defineConfig({
  plugins: [react()],
  base: "./",
  build: { outDir: "dist-harness", emptyOutDir: true, rollupOptions: { input: path.resolve(__dirname, "viewer-harness.html") } },
  resolve: { alias: { "@": path.resolve(__dirname, "./src") } },
});
