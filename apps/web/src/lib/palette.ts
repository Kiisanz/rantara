// Colors used inside the WebGL map, where CSS variables are unavailable. Keep in step with the
// --positive / --route tokens in index.css.
export const palette = {
  best: "#30d158",
  selected: "#0a84ff",
  corridor: "#8e96a3",
  hub: "#8e96a3",
  label: "#f5f5f7",
  halo: "#0b0d10",
} as const

/**
 * Air temperature when a segment is passed, sejuk → panas: cyan through a pale blue-white to
 * yellow, orange and red (Apple system colors). The pale middle keeps the ramp away from green,
 * which would read as "best route". Also drives the legend gradient.
 */
export const tempScale: [number, string][] = [
  [18, "#64d2ff"],
  [22, "#d6ecff"],
  [25, "#ffd60a"],
  [28, "#ff9f0a"],
  [32, "#ff453a"],
]
