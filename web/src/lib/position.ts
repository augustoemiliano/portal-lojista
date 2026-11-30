export type Placement = "top" | "bottom-start";

const GAP = 6;
const EDGE = 8;

/**
 * Places an open popover (top layer, position: fixed) next to its anchor.
 * Prefers the given side and flips to the other one when it does not fit.
 * CSS anchor positioning is not available in every target browser yet, so this stays in script.
 */
export function placeNear(el: HTMLElement, anchor: HTMLElement, placement: Placement) {
  const a = anchor.getBoundingClientRect();
  const w = el.offsetWidth;
  const h = el.offsetHeight;
  // clientWidth/Height leave out the scrollbar, so the popover never slides under it.
  const vw = document.documentElement.clientWidth;
  const vh = document.documentElement.clientHeight;

  const fitsAbove = a.top - GAP - h >= EDGE;
  const fitsBelow = a.bottom + GAP + h <= vh - EDGE;
  const above = placement === "top" ? fitsAbove || !fitsBelow : !fitsBelow && fitsAbove;

  const top = above ? a.top - GAP - h : a.bottom + GAP;
  const preferredLeft = placement === "top" ? a.left + a.width / 2 - w / 2 : a.left;
  const left = Math.max(EDGE, Math.min(preferredLeft, vw - w - EDGE));

  el.style.top = `${Math.round(top)}px`;
  el.style.left = `${Math.round(left)}px`;
  el.dataset["side"] = above ? "top" : "bottom";
}

/** popover="hint" where supported; the invalid value falls back to "manual" elsewhere. */
export function supportsHint(): boolean {
  const probe = document.createElement("div");
  probe.setAttribute("popover", "hint");
  return (probe as HTMLElement & { popover?: string | null }).popover === "hint";
}
