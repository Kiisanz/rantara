/** Common trucks for produce, with a typical payload. Any other load can be typed in. */
export interface Vehicle {
  id: "pickup" | "light" | "medium" | "heavy"
  name: string
  /** What traders call it. */
  alias: string
  kg: number
}

export const VEHICLES: Vehicle[] = [
  { id: "pickup", name: "Pikap", alias: "Bak terbuka", kg: 1000 },
  { id: "light", name: "Truk engkel", alias: "CDE", kg: 2500 },
  { id: "medium", name: "Truk double", alias: "CDD", kg: 5000 },
  { id: "heavy", name: "Truk fuso", alias: "Kelas sedang", kg: 8000 },
]

export const vehicleFor = (kg: number) => VEHICLES.find((v) => v.kg === kg)

export const formatTonnes = (kg: number) =>
  `${(kg / 1000).toLocaleString("id-ID", { maximumFractionDigits: 2 })} ton`

/** `Pikap, 1 ton`, or just the weight for a custom load. */
export function loadLabel(kg: number): string {
  const vehicle = vehicleFor(kg)
  return vehicle ? `${vehicle.name}, ${formatTonnes(kg)}` : formatTonnes(kg)
}
