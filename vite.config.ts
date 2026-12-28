import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Cấu hình cho Tauri: cổng cố định, không xóa màn hình để thấy lỗi Rust.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2021", outDir: "dist" },
});
