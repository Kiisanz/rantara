import { resolve } from "node:path"
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { defineConfig, loadEnv, type Plugin } from "vite"

// The map lives at /peta: nginx serves peta.html for it (try_files $uri.html), and in
// development this does the same.
function cleanUrls(): Plugin {
  return {
    name: "rantara-clean-urls",
    configureServer(server) {
      server.middlewares.use((req, _res, next) => {
        if (req.url === "/peta" || req.url?.startsWith("/peta?")) req.url = req.url.replace("/peta", "/peta.html")
        next()
      })
    },
  }
}

// The API key never reaches the browser bundle: in development this proxy adds it, in
// production nginx does (deploy/nginx). Variables without the VITE_ prefix stay server-side.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, import.meta.dirname, "RANTARA_")
  const target = env.RANTARA_API_URL ?? "http://127.0.0.1:3000"

  return {
    plugins: [react(), tailwindcss(), cleanUrls()],
    resolve: {
      alias: {
        "@": resolve(import.meta.dirname, "./src"),
      },
    },
    // MapLibre loads its own web worker relative to its module; pre-bundling breaks that URL.
    optimizeDeps: { exclude: ["maplibre-gl"] },
    build: {
      rollupOptions: {
        input: {
          main: resolve(import.meta.dirname, "index.html"),
          peta: resolve(import.meta.dirname, "peta.html"),
          embed: resolve(import.meta.dirname, "embed.html"),
        },
        output: {
          // MapLibre is most of the bundle and changes far less often than the app: its own
          // chunk keeps it in the browser cache across deploys.
          codeSplitting: {
            groups: [{ name: "maplibre", test: /node_modules[\\/]maplibre-gl/ }],
          },
        },
      },
    },
    server: {
      proxy: {
        "/api": {
          target,
          changeOrigin: true,
          headers: env.RANTARA_API_KEY ? { "X-Api-Key": env.RANTARA_API_KEY } : {},
        },
      },
    },
  }
})
