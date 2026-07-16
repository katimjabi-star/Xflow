import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { createReadStream, existsSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

const repoRoot = resolve(__dirname, "..", "..");

function serveModels() {
  return {
    name: "serve-models",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (!req.url?.startsWith("/models/")) {
          return next();
        }
        const path = join(repoRoot, decodeURIComponent(req.url.split("?")[0]));
        if (!path.startsWith(join(repoRoot, "models")) || !existsSync(path)) {
          res.statusCode = 404;
          return res.end("not found");
        }
        const stat = statSync(path);
        res.setHeader("Content-Length", stat.size);
        res.setHeader(
          "Content-Type",
          path.endsWith(".json") ? "application/json" : "application/octet-stream",
        );
        res.setHeader("Cache-Control", "public, max-age=3600");
        createReadStream(path).pipe(res);
      });
    },
  };
}

export default defineConfig({
  plugins: [react(), serveModels()],
  server: {
    headers: {
      "Cross-Origin-Opener-Policy": "same-origin",
      "Cross-Origin-Embedder-Policy": "require-corp",
    },
    fs: {
      allow: [repoRoot],
    },
  },
  optimizeDeps: {
    exclude: ["onnxruntime-web", "@xvoice/web"],
  },
});
