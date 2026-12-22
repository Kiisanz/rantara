import { ChevronLeftIcon } from "lucide-react"

import { Button } from "@/components/ui/button"

/** Top of a detail view: back to the overview, and what kind of thing is shown. */
export function ViewBar({
  kind,
  onBack,
}: {
  kind: string
  onBack: () => void
}) {
  return (
    <div className="flex items-center justify-between gap-2">
      <Button variant="ghost" size="sm" className="-ml-2" onClick={onBack}>
        <ChevronLeftIcon data-icon="inline-start" />
        Semua rute
      </Button>
      <span className="rt-eyebrow">{kind}</span>
    </div>
  )
}
