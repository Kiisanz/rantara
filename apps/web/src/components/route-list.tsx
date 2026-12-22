import { ChevronRightIcon } from "lucide-react"

import { formatMinutes, formatPercent, formatRupiah } from "@/lib/format"
import type { RankedRoute } from "@/lib/routes"
import { cn } from "@/lib/utils"

/** Ranked routes, one line each; a row opens the route's own view. */
export function RouteList({
  routes,
  selectedId,
  onOpen,
}: {
  routes: RankedRoute[]
  selectedId: string | null
  onOpen: (id: string) => void
}) {
  return (
    <ol className="flex flex-col gap-0.5" aria-label="Peringkat rute">
      {routes.map((route) => (
        <li key={route.id}>
          <button
            type="button"
            onClick={() => onOpen(route.id)}
            className={cn(
              "rt-row",
              route.id === selectedId && "is-selected",
              route.rank === 1 && "is-best"
            )}
          >
            <span className="rt-row__rank" aria-hidden="true">
              {route.rank}
            </span>
            <span className="flex min-w-0 flex-1 flex-col gap-0.5 text-left">
              <span className="truncate font-medium">
                {route.originName} → {route.destinationName}
              </span>
              <span className="truncate text-xs text-muted-foreground">
                Tiba {route.arrivesAt ?? "—"}
                {route.waitH > 0
                  ? ` · tunggu ${formatMinutes(Math.round(route.waitH * 60))}`
                  : ` · susut ${formatPercent(route.spoilagePct)}`}
                {route.peakDiscountPct > 0 && " · lewat jam ramai"}
                {route.rain !== "none" && " · hujan"}
              </span>
            </span>
            <span
              className={cn(
                "rt-figure text-sm",
                route.rank === 1 && "text-positive"
              )}
            >
              {formatRupiah(route.netPerKg)}
            </span>
            <ChevronRightIcon className="rt-row__chevron" aria-hidden="true" />
          </button>
        </li>
      ))}
    </ol>
  )
}
