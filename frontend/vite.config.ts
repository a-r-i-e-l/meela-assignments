import { extname } from "node:path";
import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  envDir: false,
  plugins: [
    solid(),
    {
      name: "asset-404",
      configureServer(server) {
        server.middlewares.use((req, _res, next) => {
          // Keep Vite's SPA fallback from serving index.html for missing files.
          const path = req.url?.split("?")[0] ?? "";
          if (path === "/assets" || path.startsWith("/assets/") || extname(path)) {
            req.headers.accept = "application/octet-stream";
          }
          next();
        });
      },
    },
  ],
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
    proxy: { "^/api(?:/|\\?|$)": "http://127.0.0.1:3005" },
  },
  build: { outDir: "dist" },
});
