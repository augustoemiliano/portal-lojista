import { createEffect, createSignal, onCleanup } from "solid-js";

const DURATION = 3200;
const [message, setMessage] = createSignal<{ text: string; at: number } | null>(null);

/** Shows a short, non-blocking message. */
export function showToast(text: string) {
  setMessage({ text, at: Date.now() });
}

/**
 * Mount once at the app root. The visible toast is a manual popover, re-shown on every
 * message so it stays above an open dialog. Screen readers get the text from a separate,
 * always-rendered live region, since content inside a hidden popover is not announced reliably.
 */
export function ToastRegion() {
  let el!: HTMLDivElement;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const hide = () => {
    if (el.isConnected && el.matches(":popover-open")) el.hidePopover();
    setMessage(null);
  };

  createEffect(() => {
    const m = message();
    clearTimeout(timer);
    if (!m) return;
    if (el.matches(":popover-open")) el.hidePopover();
    el.showPopover();
    timer = setTimeout(hide, DURATION);
  });

  onCleanup(() => clearTimeout(timer));

  return (
    <>
      <div class="sr-only" role="status" aria-live="polite">
        {message()?.text ?? ""}
      </div>
      <div ref={el} class="toast" popover="manual" aria-hidden="true">
        {message()?.text ?? ""}
      </div>
    </>
  );
}
