import { tempScale } from "@/lib/palette"

/** Key for the selected route's colors: air temperature when each segment is passed. */
export function TemperatureLegend({
  depart,
  forecast,
  rain = false,
}: {
  /** Departure hour label, `04.00`. */
  depart: string
  forecast: boolean
  /** The selected route meets rain: explain the drop markers. */
  rain?: boolean
}) {
  const [min] = tempScale[0]
  const [max] = tempScale[tempScale.length - 1]
  const gradient = tempScale
    .map(([temp, color]) => `${color} ${((temp - min) / (max - min)) * 100}%`)
    .join(", ")
  return (
    <figure
      className="rt-glass rt-legend"
      aria-label={`Suhu saat dilewati, ${min} sampai ${max} derajat`}
    >
      <figcaption className="rt-legend__title">Suhu saat dilewati</figcaption>
      <span
        className="rt-legend__bar"
        style={{ background: `linear-gradient(90deg, ${gradient})` }}
        aria-hidden="true"
      />
      <span className="rt-legend__scale rt-figure" aria-hidden="true">
        <span>{min}°</span>
        <span>{max}°</span>
      </span>
      <span className="rt-legend__note">
        Berangkat {depart} · {forecast ? "prakiraan per jam" : "perkiraan umum"}
      </span>
      {rain && (
        <span className="rt-legend__rain">
          <span className="rt-rain-dot" aria-hidden="true" />
          Hujan di ruas itu
        </span>
      )}
    </figure>
  )
}
