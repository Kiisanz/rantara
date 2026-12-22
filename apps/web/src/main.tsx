import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import { showTruncatedTitles } from "@/lib/truncation-titles"

import "./index.css"
import App from "./App.tsx"

showTruncatedTitles()

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>
)
