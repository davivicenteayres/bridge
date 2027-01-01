import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  define: { BRIDGE_VERSION: JSON.stringify(process.env["KB_VERSION"] ?? "0.1.0") },
  clearScreen: false,
  server: { port: 5173, strictPort: true, fs: { allow: [".", "../Resources"] } },
});
