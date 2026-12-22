import type { Vehicle } from "@/lib/vehicles"

/**
 * Side views drawn on one scale (one viewBox), so a larger truck also looks larger. Line art in
 * `currentColor` with a faint body fill, to match the calm map.
 */
export function VehicleArt({
  id,
  className,
}: {
  id: Vehicle["id"]
  className?: string
}) {
  return (
    <svg viewBox="0 0 120 46" className={className} aria-hidden="true">
      <g
        fill="currentColor"
        fillOpacity="0.08"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
      >
        {BODIES[id]}
      </g>
      <g fill="var(--card)" stroke="currentColor" strokeWidth="1.6">
        {WHEELS[id].map((cx) => (
          <g key={cx}>
            <circle cx={cx} cy="38" r="6" />
            <circle
              cx={cx}
              cy="38"
              r="2"
              fill="currentColor"
              fillOpacity="0.5"
              stroke="none"
            />
          </g>
        ))}
      </g>
      <line
        x1="2"
        x2="118"
        y1="44.5"
        y2="44.5"
        stroke="currentColor"
        strokeOpacity="0.25"
        strokeWidth="1"
      />
    </svg>
  )
}

const BODIES: Record<Vehicle["id"], React.ReactNode> = {
  // Bonneted cab, open bed with a low side rail.
  pickup: (
    <>
      <path d="M18 36 V25 H62 V36 Z" />
      <path d="M62 36 V16 Q62 14 64 14 H79 L88 24 H98 Q102 24 102 28 V36 Z" />
      <path d="M67 17 H78 L84 24 H67 Z" fillOpacity="0.2" />
    </>
  ),
  // Cab-over, short box, single rear wheels.
  light: (
    <>
      <path d="M12 34 V10 H76 V34 Z" />
      <path d="M79 36 V12 Q79 10 81 10 H98 L106 22 V36 Z" />
      <path d="M84 14 H97 L102 22 H84 Z" fillOpacity="0.2" />
    </>
  ),
  // Cab-over, longer and taller box, dual rear axle look.
  medium: (
    <>
      <path d="M6 34 V6 H80 V34 Z" />
      <path d="M83 36 V8 Q83 6 85 6 H103 L111 19 V36 Z" />
      <path d="M88 10 H102 L107 19 H88 Z" fillOpacity="0.2" />
    </>
  ),
  // Larger cab-over with the longest box.
  heavy: (
    <>
      <path d="M2 34 V2 H84 V34 Z" />
      <path d="M87 36 V4 Q87 2 89 2 H108 L116 16 V36 Z" />
      <path d="M92 6 H107 L112 16 H92 Z" fillOpacity="0.2" />
      <path d="M2 18 H84" strokeOpacity="0.35" />
    </>
  ),
}

const WHEELS: Record<Vehicle["id"], number[]> = {
  pickup: [30, 90],
  light: [26, 94],
  medium: [20, 34, 98],
  heavy: [14, 28, 104],
}
