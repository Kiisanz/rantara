import { LocateFixedIcon, MinusIcon, PlusIcon } from "lucide-react"
import type * as maplibregl from "maplibre-gl"

import { Button } from "@/components/ui/button"
import { Separator } from "@/components/ui/separator"

export function MapControls({
  map,
  onRecenter,
}: {
  map: maplibregl.Map | null
  onRecenter: () => void
}) {
  return (
    <div className="rt-controls">
      <div className="rt-glass flex flex-col rounded-2xl p-1">
        <Button
          variant="ghost"
          size="icon"
          aria-label="Perbesar peta"
          onClick={() => map?.zoomIn()}
        >
          <PlusIcon />
        </Button>
        <Separator />
        <Button
          variant="ghost"
          size="icon"
          aria-label="Perkecil peta"
          onClick={() => map?.zoomOut()}
        >
          <MinusIcon />
        </Button>
      </div>
      <div className="rt-glass rounded-2xl p-1">
        <Button
          variant="ghost"
          size="icon"
          aria-label="Tampilkan semua rute"
          onClick={onRecenter}
        >
          <LocateFixedIcon />
        </Button>
      </div>
    </div>
  )
}
