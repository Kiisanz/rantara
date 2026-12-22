import { SparklesIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { Slider } from "@/components/ui/slider"
import type { DepartureSweep } from "@/lib/api"
import {
  bestNet,
  departureLabel,
  hourLabel,
  inBestWindow,
} from "@/lib/departures"
import { formatRupiah } from "@/lib/format"
import { cn } from "@/lib/utils"

/**
 * "Kapan sebaiknya berangkat?": the best net value per kg for every departure over the next
 * day as bars, the best window highlighted, and a slider (or a tap on a bar) to pick one.
 */
export function DeparturePlanner({
  sweep,
  value,
  onChange,
  now,
  loading,
}: {
  sweep: DepartureSweep | null
  value: string | null
  onChange: (departsAt: string) => void
  now: Date
  loading: boolean
}) {
  if (!sweep || !value) {
    return (
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-14 w-full" />
      </div>
    )
  }
  const options = sweep.options
  const index = Math.max(
    0,
    options.findIndex((o) => o.departs_at === value)
  )
  const values = options.map(bestNet).filter((v): v is number => v !== null)
  const max = Math.max(...values)
  // Bars start a little under the worst hour so differences show without exaggerating them.
  const floor = Math.min(...values) - (max - Math.min(...values)) * 0.25 - 1
  const window = sweep.best_window
  const selected = options[index]
  const selectedNet = bestNet(selected)
  const gap =
    window && selectedNet !== null ? window.net_per_kg - selectedNet : 0
  const best = inBestWindow(sweep, value)

  return (
    <section aria-labelledby="depart-title" className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between gap-3">
        <h3 id="depart-title" className="rt-eyebrow">
          Waktu berangkat
        </h3>
        <span className={cn("rt-figure text-sm", loading && "opacity-60")}>
          {departureLabel(value, now)}
        </span>
      </div>

      <p className="text-xs leading-relaxed text-muted-foreground">
        Nilai bersih per kg rute terbaik untuk setiap jam berangkat dalam 24 jam
        ke depan, dengan prakiraan cuaca, jam bongkar muat, dan jam ramai pasar.
      </p>
      <div className="rt-hours" aria-hidden="true">
        {options.map((option) => {
          const net = bestNet(option)
          return (
            <button
              key={option.departs_at}
              type="button"
              tabIndex={-1}
              className={cn(
                "rt-hours__bar",
                inBestWindow(sweep, option.departs_at) && "is-best",
                option.departs_at === value && "is-selected"
              )}
              style={{
                height:
                  net === null
                    ? "8%"
                    : `${Math.max(8, ((net - floor) / (max - floor)) * 100)}%`,
              }}
              title={`${departureLabel(option.departs_at, now)}: ${net === null ? "—" : formatRupiah(net)}/kg`}
              onClick={() => onChange(option.departs_at)}
            />
          )
        })}
      </div>
      <Slider
        min={0}
        max={options.length - 1}
        step={1}
        value={[index]}
        onValueChange={(next) => {
          const position = Array.isArray(next) ? next[0] : next
          const option = options[position]
          if (option) onChange(option.departs_at)
        }}
        aria-label="Jam berangkat"
      />
      <div className="rt-hours__axis rt-figure" aria-hidden="true">
        {options
          .filter((_, i) => i % 6 === 0)
          .map((option) => (
            <span key={option.departs_at}>{hourLabel(option.departs_at)}</span>
          ))}
      </div>

      {window && (
        <div className="flex flex-col items-start gap-2 text-xs">
          <p className="text-muted-foreground">
            {best ? (
              <>
                <span className="text-positive">Waktu berangkat terbaik</span> ·{" "}
                {hourLabel(window.starts_at)}–{hourLabel(window.ends_at)}
              </>
            ) : (
              <>
                <span className="rt-figure text-foreground">
                  {formatRupiah(gap)}/kg
                </span>{" "}
                di bawah waktu terbaik ({hourLabel(window.starts_at)}–
                {hourLabel(window.ends_at)})
              </>
            )}
          </p>
          {!best && (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onChange(window.best_departs_at)}
            >
              <SparklesIcon data-icon="inline-start" />
              Gunakan waktu terbaik
            </Button>
          )}
        </div>
      )}
    </section>
  )
}
