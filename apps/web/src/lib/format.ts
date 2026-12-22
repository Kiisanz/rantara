const months = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "Mei",
  "Jun",
  "Jul",
  "Agu",
  "Sep",
  "Okt",
  "Nov",
  "Des",
]
const rupiah = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 0 })
const decimal = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 1 })

export const formatRupiah = (value: number) =>
  `Rp${rupiah.format(Math.round(value))}`

export const formatPercent = (value: number, signed = false) =>
  `${signed && value > 0 ? "+" : value < 0 ? "−" : ""}${decimal.format(Math.abs(value))}%`

export const formatMinutes = (minutes: number) => {
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  return h ? `${h} j ${m.toString().padStart(2, "0")} m` : `${m} m`
}

/** `2026-12-22` → `22 Des`. Dates are calendar days in WIB, so they are read as UTC. */
export const formatDay = (iso: string, withYear = false) => {
  const d = new Date(`${iso}T00:00:00Z`)
  return `${d.getUTCDate()} ${months[d.getUTCMonth()]}${withYear ? ` ${d.getUTCFullYear()}` : ""}`
}

const wib = new Intl.DateTimeFormat("id-ID", {
  timeZone: "Asia/Jakarta",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
})

export const formatTimeWib = (date: Date) =>
  `${wib.format(date).replace(".", ":")} WIB`

/** "3 jam lalu", "kemarin", ... for a past instant. */
export function formatAgo(iso: string, now = new Date()): string {
  const minutes = Math.max(
    0,
    Math.round((now.getTime() - new Date(iso).getTime()) / 60000)
  )
  if (minutes < 1) return "baru saja"
  if (minutes < 60) return `${minutes} menit lalu`
  const hours = Math.round(minutes / 60)
  if (hours < 24) return `${hours} jam lalu`
  const days = Math.round(hours / 24)
  return days === 1 ? "kemarin" : `${days} hari lalu`
}

export const SOURCE_NAMES: Record<string, string> = {
  pihps: "PIHPS",
  sp2kp: "SP2KP",
}

export const CHAIN_NAMES: Record<string, string> = {
  farmgate: "petani",
  wholesale: "grosir",
  retail: "eceran",
}

/** Variant alone, for rows that already say "cabai". */
export const SHORT_VARIANT_NAMES: Record<string, string> = {
  curly: "merah keriting",
  large: "merah besar",
  red: "rawit merah",
  green: "rawit hijau",
}

export const RAIN_NAMES: Record<string, string> = {
  light: "Hujan ringan",
  moderate: "Hujan sedang",
  heavy: "Hujan lebat",
}

/** `1,2 mm/j` */
/** Kilometres with at most one decimal, Indonesian style ("307,6 km"). */
export const formatKm = (km: number) =>
  `${km.toLocaleString("id-ID", { maximumFractionDigits: 1 })} km`

export const formatRain = (mm: number) =>
  `${new Intl.NumberFormat("id-ID", { maximumFractionDigits: 1 }).format(mm)} mm/j`

export const formatTemp = (min: number, max = min) =>
  Math.round(min) === Math.round(max)
    ? `${Math.round(min)}°`
    : `${Math.round(min)}–${Math.round(max)}°`

export const VARIANT_NAMES: Record<string, string> = {
  curly: "cabai merah keriting",
  large: "cabai merah besar",
  red: "cabai rawit merah",
  green: "cabai rawit hijau",
}
