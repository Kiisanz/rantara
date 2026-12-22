import { useState } from "react"

import { VehicleArt } from "@/components/vehicle-art"
import { Input } from "@/components/ui/input"
import { cn } from "@/lib/utils"
import { VEHICLES, formatTonnes, vehicleFor } from "@/lib/vehicles"

const MAX_TONNES = 30

/** The truck, which sets the load; per-truck costs are spread over every kilogram of it. */
export function VehiclePicker({
  value,
  onChange,
}: {
  value: number
  onChange: (kg: number) => void
}) {
  const current = vehicleFor(value)
  const [draft, setDraft] = useState<string | null>(null)
  const shown = draft ?? (current ? "" : String(value / 1000).replace(".", ","))
  const commit = (text: string) => {
    const tonnes = Number(text.replace(",", "."))
    if (Number.isFinite(tonnes) && tonnes >= 0.1 && tonnes <= MAX_TONNES)
      onChange(Math.round(tonnes * 1000))
  }

  return (
    <section aria-labelledby="vehicle-title" className="flex flex-col gap-3">
      <h3 id="vehicle-title" className="rt-eyebrow">
        Kendaraan dan muatan
      </h3>
      <div
        role="radiogroup"
        aria-labelledby="vehicle-title"
        className="grid grid-cols-2 gap-2"
      >
        {VEHICLES.map((vehicle) => {
          const checked = current?.id === vehicle.id
          return (
            <button
              key={vehicle.id}
              type="button"
              role="radio"
              aria-checked={checked}
              className={cn("rt-vehicle", checked && "is-checked")}
              onClick={() => {
                setDraft(null)
                onChange(vehicle.kg)
              }}
            >
              <VehicleArt id={vehicle.id} className="rt-vehicle__art" />
              <span className="flex items-baseline justify-between gap-2">
                <span className="text-sm font-medium">{vehicle.name}</span>
                <span className="rt-figure text-xs text-muted-foreground">
                  {formatTonnes(vehicle.kg)}
                </span>
              </span>
              <span className="text-xs text-muted-foreground">
                {vehicle.alias}
              </span>
            </button>
          )
        })}
      </div>
      <label className="flex items-center justify-between gap-3 text-sm">
        <span className="text-muted-foreground">Muatan lain</span>
        <span className="flex items-center gap-2">
          <Input
            type="text"
            inputMode="decimal"
            placeholder="Contoh 3,5"
            aria-label="Muatan lain dalam ton"
            className="h-8 w-28 text-right"
            value={shown}
            onChange={(event) => {
              setDraft(event.target.value)
              commit(event.target.value)
            }}
            onBlur={() => setDraft(null)}
          />
          <span className="text-muted-foreground">ton</span>
        </span>
      </label>
      <p className="text-xs leading-relaxed text-muted-foreground">
        Biaya per truk (antre, bongkar muat, tol) dibagi ke seluruh muatan;
        ongkos jarak dihitung per ton-km. Maksimal {MAX_TONNES} ton.
      </p>
    </section>
  )
}
