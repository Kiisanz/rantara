import {
  animate,
  motion,
  useDragControls,
  useMotionValue,
  useMotionValueEvent,
} from "motion/react"
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"

/** Apple's momentum projection (Designing Fluid Interfaces): where a flick would come to rest. */
function project(velocity: number, deceleration = 0.998) {
  return ((velocity / 1000) * deceleration) / (1 - deceleration)
}

const TOP_GAP = 56

/**
 * A non-modal sheet over the map with three detents: peek (summary), half and full. Drag the
 * handle area; release velocity is projected forward and handed to the spring.
 */
export function BottomSheet({
  peek,
  children,
  onVisibleHeightChange,
  label,
  expandKey = 0,
}: {
  peek: ReactNode
  /** Increment to raise the sheet to half height (e.g. to show something just opened). */
  expandKey?: number
  children: ReactNode
  onVisibleHeightChange?: (height: number) => void
  label: string
}) {
  const [viewport, setViewport] = useState(() => window.innerHeight)
  const peekRef = useRef<HTMLDivElement>(null)
  const [peekHeight, setPeekHeight] = useState(220)
  const controls = useDragControls()
  const height = viewport - TOP_GAP
  const detents = [
    0,
    Math.round(height * 0.45),
    Math.max(0, height - peekHeight),
  ]
  const y = useMotionValue(detents[2])
  const reduceMotion = window.matchMedia(
    "(prefers-reduced-motion: reduce)"
  ).matches

  useEffect(() => {
    const onResize = () => setViewport(window.innerHeight)
    window.addEventListener("resize", onResize)
    return () => window.removeEventListener("resize", onResize)
  }, [])

  useLayoutEffect(() => {
    if (!peekRef.current) return
    const observer = new ResizeObserver(([entry]) =>
      setPeekHeight(Math.ceil(entry.borderBoxSize[0].blockSize) + 28)
    )
    observer.observe(peekRef.current)
    return () => observer.disconnect()
  }, [])

  // Keep the collapsed detent glued to the peek content as it loads or the viewport changes.
  useEffect(() => {
    if (y.get() >= detents[1]) y.set(detents[2])
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [detents[2]])

  useMotionValueEvent(y, "change", (value) =>
    onVisibleHeightChange?.(height - value)
  )
  useEffect(
    () => onVisibleHeightChange?.(height - y.get()),
    [height, onVisibleHeightChange, y]
  )

  const settle = (velocity: number) => {
    const projected = y.get() + project(velocity)
    const target = detents.reduce((a, b) =>
      Math.abs(b - projected) < Math.abs(a - projected) ? b : a
    )
    animate(
      y,
      target,
      reduceMotion
        ? { duration: 0 }
        : // A little bounce only when the sheet was flicked (Apple: damping ~0.8 for momentum).
          {
            type: "spring",
            bounce: Math.abs(velocity) > 600 ? 0.18 : 0,
            duration: 0.4,
            velocity,
          }
    )
  }

  useEffect(() => {
    if (expandKey === 0 || y.get() <= detents[1]) return
    animate(
      y,
      detents[1],
      reduceMotion
        ? { duration: 0 }
        : { type: "spring", bounce: 0, duration: 0.4 }
    )
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [expandKey])

  const cycle = () => {
    const current = y.get()
    const index = detents.findIndex((d) => Math.abs(d - current) < 4)
    const next = index <= 0 ? detents[2] : detents[index - 1]
    animate(
      y,
      next,
      reduceMotion
        ? { duration: 0 }
        : { type: "spring", bounce: 0, duration: 0.4 }
    )
  }

  return (
    <motion.section
      aria-label={label}
      className="rt-glass rt-sheet"
      style={{ y, height, top: TOP_GAP }}
      drag="y"
      dragControls={controls}
      dragListener={false}
      dragConstraints={{ top: 0, bottom: detents[2] }}
      dragElastic={0.12}
      dragMomentum={false}
      onDragEnd={(_, info) => settle(info.velocity.y)}
    >
      <div
        className="rt-sheet__grab"
        onPointerDown={(event) => controls.start(event)}
        style={{ touchAction: "none" }}
      >
        <button
          type="button"
          className="rt-sheet__handle"
          aria-label="Perbesar atau perkecil panel"
          onClick={cycle}
        />
        <div ref={peekRef}>{peek}</div>
      </div>
      <div className="rt-sheet__body">{children}</div>
    </motion.section>
  )
}
