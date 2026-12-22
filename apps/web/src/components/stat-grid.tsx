import { cn } from "@/lib/utils"

export interface Stat {
  label: string
  value: string
  /** Shown under the value, smaller. */
  note?: string
  tone?: "positive" | "warning"
}

/** A few key figures side by side: the glanceable part of a detail view. */
export function StatGrid({ stats }: { stats: Stat[] }) {
  return (
    <dl
      className="rt-stats"
      style={{
        gridTemplateColumns: `repeat(${stats.length}, minmax(max-content, 1fr))`,
      }}
    >
      {stats.map((stat) => (
        <div key={stat.label} className="rt-stat">
          <dt className="rt-stat__label">{stat.label}</dt>
          <dd
            className={cn(
              "rt-stat__value rt-figure",
              stat.tone && `is-${stat.tone}`
            )}
          >
            {stat.value}
          </dd>
          {stat.note && <dd className="rt-stat__note">{stat.note}</dd>}
        </div>
      ))}
    </dl>
  )
}
