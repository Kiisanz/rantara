import type { DepartureOption, DepartureSweep } from "./api"

const DAYS = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"]

/** `2026-12-23T04:00` → `04.00`. */
export const hourLabel = (departsAt: string) =>
  departsAt.slice(11, 16).replace(":", ".")

/** `Hari ini 23.00`, `Besok 04.00`, or `Kam 04.00` further out. `now` is any instant. */
export function departureLabel(departsAt: string, now: Date): string {
  const day = (iso: string) =>
    Date.UTC(+iso.slice(0, 4), +iso.slice(5, 7) - 1, +iso.slice(8, 10))
  const wibToday = new Date(now.getTime() + 7 * 3600_000)
    .toISOString()
    .slice(0, 10)
  const days = Math.round((day(departsAt) - day(wibToday)) / 86_400_000)
  const prefix =
    days === 0
      ? "Hari ini"
      : days === 1
        ? "Besok"
        : DAYS[new Date(day(departsAt)).getUTCDay()]
  return `${prefix} ${hourLabel(departsAt)}`
}

/** The same label inside a sentence: `besok 04.00`, `hari ini 23.00`. */
export const departureInline = (departsAt: string, now: Date) => {
  const label = departureLabel(departsAt, now)
  return label.startsWith("Hari") || label.startsWith("Besok")
    ? label.charAt(0).toLowerCase() + label.slice(1)
    : label
}

/** Best net value per kg at a departure, over every corridor. */
export const bestNet = (option: DepartureOption) =>
  option.corridors[0]?.net_per_kg ?? null

export function inBestWindow(
  sweep: DepartureSweep,
  departsAt: string
): boolean {
  const window = sweep.best_window
  return (
    !!window && departsAt >= window.starts_at && departsAt <= window.ends_at
  )
}
