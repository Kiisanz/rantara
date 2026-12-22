/** Status of a market's unloading window at `now` (WIB), e.g. from `18.00–08.00`. */
export function unloadingStatus(
  window: string,
  now: Date
): { open: boolean; text: string } {
  const [opens, closes] = window.split("–").map(minutesOf)
  const minute = wibMinuteOfDay(now)
  const open =
    opens === closes ||
    (opens < closes
      ? minute >= opens && minute < closes
      : minute >= opens || minute < closes)
  const [start, end] = window.split("–")
  if (opens === closes) return { open, text: "Bongkar muat 24 jam" }
  if (open) return { open, text: `Bongkar muat s.d. ${end}` }
  const wait = (opens - minute + 1440) % 1440
  const hours = Math.floor(wait / 60)
  return {
    open,
    text: `Bongkar muat ${start} · ${hours ? `${hours} j lagi` : `${wait} m lagi`}`,
  }
}

function minutesOf(time: string): number {
  const [h, m] = time.split(".").map(Number)
  return h * 60 + m
}

function wibMinuteOfDay(now: Date): number {
  return (now.getUTCHours() * 60 + now.getUTCMinutes() + 7 * 60) % 1440
}
