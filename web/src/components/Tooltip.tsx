import { createUniqueId, onCleanup, type JSX } from "solid-js";
import { placeNear, supportsHint } from "../lib/position";

export type TooltipTriggerProps = {
  ref: (el: HTMLElement) => void;
  "aria-describedby": string;
  onPointerEnter: () => void;
  onPointerLeave: () => void;
  onFocus: () => void;
  onBlur: () => void;
  onKeyDown: (e: KeyboardEvent) => void;
};

const SHOW_DELAY = 300;
const HIDE_DELAY = 120;
let openTip: (() => void) | null = null;

/**
 * Short hint on hover and focus, rendered in the top layer with the Popover API.
 * Hoverable, dismissible with Esc and persistent while hovered or focused (WCAG 1.4.13).
 * Only for content the user can afford to miss; it is exposed as the trigger's description.
 */
export function Tooltip(props: { text: string; children: (trigger: TooltipTriggerProps) => JSX.Element }) {
  const id = `tip-${createUniqueId()}`;
  let tip!: HTMLDivElement;
  let anchor: HTMLElement | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let isOpen = false;

  const onDocKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") hide();
  };

  const show = () => {
    clearTimeout(timer);
    if (isOpen || !anchor || !tip.isConnected) return;
    if (openTip) openTip();
    tip.showPopover();
    isOpen = true;
    openTip = hide;
    placeNear(tip, anchor, "top");
    document.addEventListener("keydown", onDocKey);
  };

  function hide() {
    clearTimeout(timer);
    if (!isOpen) return;
    isOpen = false;
    if (openTip === hide) openTip = null;
    document.removeEventListener("keydown", onDocKey);
    try {
      tip.hidePopover();
    } catch {
      /* already hidden by light dismiss */
    }
  }

  const later = (fn: () => void, ms: number) => {
    clearTimeout(timer);
    timer = setTimeout(fn, ms);
  };

  onCleanup(hide);

  const trigger: TooltipTriggerProps = {
    ref: (el) => (anchor = el),
    "aria-describedby": id,
    onPointerEnter: () => later(show, SHOW_DELAY),
    onPointerLeave: () => later(hide, HIDE_DELAY),
    onFocus: show,
    onBlur: hide,
    onKeyDown: (e) => {
      if (e.key === "Escape" && isOpen) {
        e.stopPropagation();
        hide();
      }
    },
  };

  return (
    <>
      {props.children(trigger)}
      <div
        ref={(el) => {
          tip = el;
          el.setAttribute("popover", supportsHint() ? "hint" : "manual");
        }}
        id={id}
        class="tip"
        role="tooltip"
        onPointerEnter={() => clearTimeout(timer)}
        onPointerLeave={() => later(hide, HIDE_DELAY)}
        onToggle={(e) => {
          if ((e as ToggleEvent).newState === "closed") hide();
        }}
      >
        {props.text}
      </div>
    </>
  );
}
