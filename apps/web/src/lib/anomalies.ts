import type { Anomaly, MarketPrice } from "./api"
import {
  CHAIN_NAMES,
  SOURCE_NAMES,
  VARIANT_NAMES,
  formatDay,
  formatPercent,
  formatRupiah,
} from "./format"

/** Anomalies worth interrupting for: high and medium severity. */
export function notable(anomalies: Anomaly[]): Anomaly[] {
  return anomalies.filter((a) => a.severity !== "low")
}

/** A few words for the summary pill, e.g. `Petani Kab. Cirebon +140%`. */
export function summarizeAnomaly(anomaly: Anomaly): string {
  const price = anomaly.price
  switch (anomaly.kind) {
    case "price_outlier":
      return price
        ? `${capitalize(CHAIN_NAMES[price.chain_level])} ${price.location.name} ${formatPercent(anomaly.change_pct ?? 0, true)}`
        : "Harga janggal"
    case "stale_value":
      return price
        ? `${capitalize(CHAIN_NAMES[price.chain_level])} ${price.location.name} tetap ${anomaly.unchanged_days} hari`
        : "Harga tidak berubah"
    case "inverted_chain":
      return price
        ? `${price.location.name}: harga ${CHAIN_NAMES[price.chain_level]} terlalu tinggi`
        : "Rantai harga terbalik"
    case "late_source":
      return `Data ${SOURCE_NAMES[anomaly.source ?? ""] ?? anomaly.source} telat ${anomaly.age_days} hari`
  }
}

/** One-line headline and a detail line, in Indonesian, for an anomaly. */
export function describeAnomaly(anomaly: Anomaly): [string, string] {
  const price = anomaly.price
  const series = (p: MarketPrice) =>
    `${capitalize(CHAIN_NAMES[p.chain_level] ?? p.chain_level)} ${VARIANT_NAMES[p.variant] ?? p.variant} di ${p.location.name}`
  const source = (p: MarketPrice) => SOURCE_NAMES[p.source] ?? p.source
  switch (anomaly.kind) {
    case "price_outlier": {
      if (!price) break
      const change = anomaly.change_pct ?? 0
      const peer = anomaly.peer_change_pct ?? 0
      const verb = change > 0 ? "naik" : "turun"
      const lagging =
        Math.sign(change) === Math.sign(peer) &&
        Math.abs(change) < Math.abs(peer)
      return [
        `${series(price)} ${lagging ? `hanya ${verb}` : verb} ${formatPercent(Math.abs(change))}`,
        `${formatRupiah(anomaly.baseline_median ?? 0)} → ${formatRupiah(price.price)} · daerah lain ${formatPercent(peer, true)} · ${source(price)}`,
      ]
    }
    case "stale_value":
      if (!price) break
      return [
        `${series(price)} tidak berubah ${anomaly.unchanged_days} hari`,
        `tetap ${formatRupiah(price.price)} · mungkin angka lama disalin ulang · ${source(price)}`,
      ]
    case "inverted_chain": {
      const higher = anomaly.higher_price
      if (!price || !higher) break
      return [
        `Harga ${CHAIN_NAMES[price.chain_level]} di ${price.location.name} di atas harga ${CHAIN_NAMES[higher.chain_level]}`,
        `${formatRupiah(price.price)} vs ${formatRupiah(higher.price)} · ${VARIANT_NAMES[price.variant] ?? price.variant} · ${source(price)}`,
      ]
    }
    case "late_source":
      return [
        `Data ${SOURCE_NAMES[anomaly.source ?? ""] ?? anomaly.source} belum masuk ${anomaly.age_days} hari`,
        `data terakhir untuk ${anomaly.latest_observed_on ? formatDay(anomaly.latest_observed_on) : "?"}`,
      ]
  }
  return ["Data janggal", anomaly.kind]
}

const capitalize = (text: string) =>
  text.charAt(0).toUpperCase() + text.slice(1)
