import { XIcon } from "lucide-react"

import { notable, summarizeAnomaly } from "@/lib/anomalies"
import type { Anomaly } from "@/lib/api"
import { cn } from "@/lib/utils"

/**
 * One line over the map (desktop) or in the sheet's summary (phones) when something in the
 * data needs a look: how many, and the most severe. Opens the list; can be dismissed for the
 * session. Hidden when nothing high or medium is flagged.
 */
export function AnomalyPill({
  anomalies,
  onOpen,
  onDismiss,
  placement,
}: {
  anomalies: Anomaly[]
  onOpen: () => void
  onDismiss: () => void
  placement: "map" | "sheet"
}) {
  const flagged = notable(anomalies)
  if (flagged.length === 0) return null
  const top = flagged[0]
  return (
    <div
      className={cn(
        "rt-alert",
        placement === "map" ? "rt-glass rt-alert--map" : "rt-alert--sheet"
      )}
      data-severity={top.severity}
      role="status"
    >
      <button type="button" className="rt-alert__open" onClick={onOpen}>
        <span className="rt-alert__dot" aria-hidden="true" />
        <span className="rt-alert__count rt-figure">
          {flagged.length} perlu diperiksa
        </span>
        <span className="rt-alert__sep" aria-hidden="true">
          ·
        </span>
        <span className="truncate">{summarizeAnomaly(top)}</span>
      </button>
      <button
        type="button"
        className="rt-alert__close"
        onClick={onDismiss}
        aria-label="Sembunyikan sampai halaman dibuka lagi"
      >
        <XIcon aria-hidden="true" />
      </button>
    </div>
  )
}
