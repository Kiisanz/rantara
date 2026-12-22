/** What the side panel (or sheet) shows: the overview, trip settings, one route, or one place. */
export type PanelView =
  | { kind: "home" }
  | { kind: "trip" }
  | { kind: "route"; id: string }
  | { kind: "place"; id: string }
  /** A point picked on the map (a factory, a farm): sources for it, or markets from it. */
  | { kind: "point"; lon: number; lat: number }
