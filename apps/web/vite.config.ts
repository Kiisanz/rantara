import { resolve } from "node:path"
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { defineConfig, loadEnv } from "vite"

// The API key never reaches the browser bundle: in development this proxy adds it, in
// production nginx does (deploy/nginx). Variables without the VITE_ prefix stay server-side.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, import.meta.dirname, "RANTARA_")
  const target = env.RANTARA_API_URL ?? "http://127.0.0.1:3000"

  return {
    plugins: [react(), tailwindcss()],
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
