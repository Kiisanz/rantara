import {
  ArrowDownRightIcon,
  ArrowUpRightIcon,
  ChevronDownIcon,
} from "lucide-react"
import { useState, type ReactNode } from "react"

import { Button } from "@/components/ui/button"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@/components/ui/empty"
import type {
  Anomalies,
  Anomaly,
  Feed,
  FeedEvent,
  MarketPrice,
} from "@/lib/api"
import {
  CHAIN_NAMES,
  SHORT_VARIANT_NAMES,
  SOURCE_NAMES,
  formatAgo,
  formatDay,
  formatPercent,
  formatRupiah,
} from "@/lib/format"
import { cn } from "@/lib/utils"

/** Moves shown before "Lihat semua". */
const MOVES_SHOWN = 5

/**
 * Data news in three short blocks: when data came in (one line), what needs a look, and what
 * moved. Every row is one line of place, one of detail, and one figure on the right.
 */
export function ChangeFeed({
  feed,
  anomalies,
  now,
}: {
  feed: Feed | null
  anomalies: Anomalies | null
  now: Date
}) {
  const [allMoves, setAllMoves] = useState(false)
  if (!feed) return null
  const flagged = (anomalies?.anomalies ?? []).filter(
    (a) => a.severity !== "low"
  )
  const stale = flagged.filter((a) => a.kind === "stale_value")
  const others = flagged.filter((a) => a.kind !== "stale_value")
  const newest = feed.sources
    .map((s) => s.last_recorded_at)
    .sort()
    .at(-1)
  const moves = allMoves ? feed.events : feed.events.slice(0, MOVES_SHOWN)

  return (
    <div className="flex flex-col gap-5">
      {newest && (
        <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <span className="rt-live-dot" aria-hidden="true" />
          {feed.sources
            .map((s) => SOURCE_NAMES[s.source] ?? s.source)
            .join(" dan ")}{" "}
          untuk{" "}
          {formatDay(
            feed.sources
              .map((s) => s.latest_observed_on)
              .sort()
              .at(-1)!
          )}{" "}
          masuk {formatAgo(newest, now)}
        </p>
      )}

      {flagged.length > 0 && (
        <section
          aria-labelledby="anomalies-title"
          className="flex flex-col gap-1"
        >
          <h3 id="anomalies-title" className="rt-eyebrow">
            Perlu dicek
          </h3>
          <ul className="rt-list">
            {others.map((a, i) => (
              <AnomalyRow key={`${a.kind}-${i}`} anomaly={a} />
            ))}
            {stale.length > 0 && <StaleGroup items={stale} />}
          </ul>
        </section>
      )}

      <section aria-labelledby="moves-title" className="flex flex-col gap-1">
        <h3 id="moves-title" className="rt-eyebrow">
          Bergerak ≥{feed.min_change_pct}% dalam {feed.window_days} hari ·{" "}
          {feed.events.length}
        </h3>
        {feed.events.length === 0 ? (
          <Empty>
            <EmptyHeader>
              <EmptyTitle>Harga tenang</EmptyTitle>
              <EmptyDescription>
                Tidak ada harga cabai yang bergerak sebesar itu minggu ini.
              </EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <>
            <ul className="rt-list">
              {moves.map((event) => (
                <MoveRow key={eventKey(event)} event={event} />
              ))}
            </ul>
            {feed.events.length > MOVES_SHOWN && (
              <Button
                variant="ghost"
                size="sm"
                className="self-start"
                onClick={() => setAllMoves((v) => !v)}
              >
                {allMoves
                  ? "Tampilkan lebih sedikit"
                  : `Lihat semua ${feed.events.length}`}
              </Button>
            )}
          </>
        )}
      </section>
    </div>
  )
}

/** One list row: a marker, the place, a detail line, and a figure. */
function Row({
  marker,
  title,
  detail,
  figure,
  figureClass,
}: {
  marker: ReactNode
  title: ReactNode
  detail: ReactNode
  figure: ReactNode
  figureClass?: string
}) {
  return (
    <li className="rt-list__row">
      <span className="rt-list__marker">{marker}</span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-sm font-medium">{title}</span>
        <span className="truncate text-xs text-muted-foreground">{detail}</span>
      </span>
      <span className={cn("rt-figure text-sm", figureClass)}>{figure}</span>
    </li>
  )
}

/** "Petani · merah besar": sentence case, as the line starts with it. */
const series = (p: MarketPrice) => capitalize(rawSeries(p))
const rawSeries = (p: MarketPrice) =>
  `${CHAIN_NAMES[p.chain_level]} · ${SHORT_VARIANT_NAMES[p.variant] ?? p.variant}`

function SeverityDot({ severity }: { severity: Anomaly["severity"] }) {
  return (
    <span
      className="rt-severity"
      data-severity={severity}
      aria-label={severity === "high" ? "Penting" : "Sedang"}
      role="img"
    />
  )
}

function AnomalyRow({ anomaly: a }: { anomaly: Anomaly }) {
  const marker = <SeverityDot severity={a.severity} />
  const p = a.price
  switch (a.kind) {
    case "price_outlier":
      if (!p) return null
      return (
        <Row
          marker={marker}
          title={p.location.name}
          detail={`${series(p)} · daerah lain ${formatPercent(a.peer_change_pct ?? 0, true)}`}
          figure={formatPercent(a.change_pct ?? 0, true)}
        />
      )
    case "inverted_chain":
      if (!p || !a.higher_price) return null
      return (
        <Row
          marker={marker}
          title={p.location.name}
          detail={`${capitalize(CHAIN_NAMES[p.chain_level])} di atas ${CHAIN_NAMES[a.higher_price.chain_level]}`}
          figure={formatRupiah(p.price)}
        />
      )
    case "late_source":
      return (
        <Row
          marker={marker}
          title={`Data ${SOURCE_NAMES[a.source ?? ""] ?? a.source} telat`}
          detail={`Terakhir untuk ${a.latest_observed_on ? formatDay(a.latest_observed_on) : "?"}`}
          figure={`${a.age_days} hari`}
        />
      )
    default:
      return null
  }
}

/** Unchanged prices are usually one cause (a figure carried forward): one row, opens to list. */
function StaleGroup({ items }: { items: Anomaly[] }) {
  const [open, setOpen] = useState(false)
  const days = items.map((a) => a.unchanged_days ?? 0)
  const places = [...new Set(items.map((a) => a.price?.location.name ?? ""))]
  const severity = items.some((a) => a.severity === "high") ? "high" : "medium"
  return (
    <li className="flex flex-col">
      <button
        type="button"
        className="rt-list__row rt-list__row--button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <span className="rt-list__marker">
          <SeverityDot severity={severity} />
        </span>
        <span className="flex min-w-0 flex-1 flex-col text-left">
          <span className="truncate text-sm font-medium">
            {items.length} harga tidak berubah
          </span>
          <span className="truncate text-xs text-muted-foreground">
            {places.join(", ")} · mungkin angka lama
          </span>
        </span>
        <span className="rt-figure text-sm">
          {Math.min(...days) === Math.max(...days)
            ? Math.min(...days)
            : `${Math.min(...days)}–${Math.max(...days)}`}{" "}
          hari
        </span>
        <ChevronDownIcon
          className={cn("rt-list__chevron", open && "is-open")}
          aria-hidden="true"
        />
      </button>
      {open && (
        <ul className="rt-list rt-list--nested">
          {items.map((a, i) =>
            a.price ? (
              <Row
                key={i}
                marker={null}
                title={a.price.location.name}
                detail={`${series(a.price)} · tetap ${formatRupiah(a.price.price)}`}
                figure={`${a.unchanged_days} hari`}
              />
            ) : null
          )}
        </ul>
      )}
    </li>
  )
}

function MoveRow({ event }: { event: FeedEvent }) {
  const { price } = event
  const up = event.change_pct > 0
  const Icon = up ? ArrowUpRightIcon : ArrowDownRightIcon
  return (
    <Row
      marker={
        <Icon className="rt-list__arrow" aria-label={up ? "Naik" : "Turun"} />
      }
      title={price.location.name}
      detail={`${series(price)} · ${formatRupiah(price.price)}`}
      figure={formatPercent(event.change_pct, true)}
    />
  )
}

const capitalize = (text: string) =>
  text.charAt(0).toUpperCase() + text.slice(1)

const eventKey = (event: FeedEvent) =>
  [
    event.price.source,
    event.price.location.level,
    event.price.location.source_ref,
    event.price.location.market_type,
    event.price.variant,
    event.price.chain_level,
  ].join("|")
