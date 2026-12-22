/**
 * Full text on hover for any `.truncate` element that is actually cut off with an ellipsis.
 * One listener for the whole page instead of a tooltip per row; text that fits gets no title.
 * Touch screens have no hover, so text that matters there wraps instead of truncating.
 */
export function showTruncatedTitles(root: Document = document) {
  root.addEventListener("pointerover", (event) => {
    const target = event.target
    if (!(target instanceof Element)) return
    const element = target.closest<HTMLElement>(".truncate")
    if (!element) return
    const cut = element.scrollWidth > element.clientWidth
    const text = element.textContent?.trim() ?? ""
    if (cut && text) element.title = text
    else element.removeAttribute("title")
  })
}
