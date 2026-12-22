import { Skeleton } from "@/components/ui/skeleton"
import type { PriceBasis } from "@/lib/api"
import { formatPercent, formatRupiah } from "@/lib/format"
import type { RankedRoute } from "@/lib/routes"

export function BestRoute({
  route,
  farmgate,
}: {
  route: RankedRoute | undefined
  farmgate: PriceBasis | undefined
}) {
  if (!route) {
    return (
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-24" />
        <Skeleton className="h-8 w-56" />
        <Skeleton className="h-4 w-40" />
      </div>
    )
  }
  return (
    <section aria-labelledby="best-route-title" className="flex flex-col gap-1">
      <p className="rt-eyebrow">Rute terbaik untuk jam ini</p>
      <h2 id="best-route-title" className="rt-title">
        {route.originName} → {route.destinationName}
      </h2>
      <p className="flex items-baseline gap-2 text-sm text-muted-foreground">
        <span className="rt-figure text-2xl text-positive">
          {formatRupiah(route.netPerKg)}
        </span>
        <span>bersih per kg</span>
      </p>
      {farmgate && route.upliftPct !== null && (
        <p className="text-sm text-muted-foreground">
          <span className="rt-figure text-foreground">
            {formatPercent(route.upliftPct, true)}
          </span>{" "}
          di atas rata-rata harga petani ({formatRupiah(farmgate.price)})
        </p>
      )}
    </section>
  )
}
