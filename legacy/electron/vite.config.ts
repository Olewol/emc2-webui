import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { pdfAssets } from "../../scripts/pdf-assets";
const root = import.meta.dirname;
const repoRoot = path.resolve(root, "../..");
const apiOrigin = process.env.EMC2_API_ORIGIN ?? "http://127.0.0.1:13245";
export default defineConfig({
  root,
  publicDir: path.join(repoRoot, "public"),
  build: { outDir: path.join(repoRoot, "dist"), emptyOutDir: true },
  plugins: [react(), pdfAssets()],
  server: {
    port: 15173,
    proxy: { "/api": apiOrigin, "/auth": apiOrigin },
    fs: { deny: ["**/.env", "**/.env.*", "**/*.env", "**/*.env.*", "**/.data/**", "**/key", "**/key.*", "**/*.sqlite*", "**/*.db*", "**/*.{crt,pem,p12,pfx}", "**/.git/**"] },
    watch: { ignored: ["**/release/**", "**/.desktop/**"] },
  },
});
