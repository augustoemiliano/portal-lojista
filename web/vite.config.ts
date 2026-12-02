/// <reference types="vitest/config" />
import { defineConfig, loadEnv } from "vite";
import solid from "vite-plugin-solid";
import { mockApi } from "./dev/mock-api.ts";

export default defineConfig(({ mode }) => {
  // PORTAL_API_URL=http://localhost:8080 npm run dev → proxy /v1 to a running core.
  // Without it, the dev mock answers /v1 (never part of a production build).
  const apiUrl = loadEnv(mode, ".", "PORTAL_")["PORTAL_API_URL"];

  return {
    plugins: [solid(), ...(apiUrl ? [] : [mockApi()])],
    server: apiUrl ? { proxy: { "/v1": { target: apiUrl, changeOrigin: false } } } : {},
    test: {
      environment: "jsdom",
      setupFiles: ["./src/test/setup.ts"],
      include: ["src/**/*.test.{ts,tsx}"],
    },
  };
});
