/** All executable frontend modules are measured, including files untouched by tests. */
import { coverageConfigDefaults, defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { sdkAlias, sdkPeers } from "./sdk-resolve";
export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: sdkAlias,
    dedupe: [...sdkPeers, "zod", "@veyndo/sdk", "@openuidev/react-lang"],
  },
  test: {
    environment: "jsdom",
    environmentOptions: {
      jsdom: { url: "http://localhost/?shop=unit-shop#merchant" },
    },
    setupFiles: ["tests/unit/setup.ts"],
    include: ["tests/unit/**/*.test.{ts,tsx}"],
    coverage: {
      provider: "v8",
      allowExternal: true,
      exclude: [
        ...coverageConfigDefaults.exclude,
        "**/extensions/apps/**/tests/**",
      ],
      include: [
        "src/**/*.{ts,tsx}",
        fileURLToPath(new URL("../components/", import.meta.url)).replaceAll(
          "\\",
          "/",
        ) + "*/ui/**/*.{ts,tsx}",
        fileURLToPath(
          new URL("../extensions/apps/", import.meta.url),
        ).replaceAll("\\", "/") + "**/*.{ts,tsx}",
      ],
      reporter: ["text-summary", "json", "json-summary", "html", "lcov"],
      reportsDirectory: "coverage",
      reportOnFailure: true,
    },
  },
});
