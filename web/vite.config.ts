import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // The page also works below a path, as in the book.
  base: "./",
  plugins: [react(), tailwindcss()],
  worker: { format: "es" },
  // The examples and schemas are outside of this folder.
  server: { port: 5180, strictPort: true, fs: { allow: [".."] } },
  preview: { port: 5181, strictPort: true },
  test: { include: ["src/**/*.test.{ts,tsx}"] },
});
