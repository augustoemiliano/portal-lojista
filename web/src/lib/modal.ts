import { createEffect, onCleanup, onMount } from "solid-js";

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

export type ModalOptions = {
  dialog: () => HTMLDialogElement | undefined;
  open: () => boolean;
  onClose: () => void;
  /** Close when the user clicks or taps outside the dialog box. */
  lightDismiss?: boolean;
};

/**
 * Drives a native <dialog> as a controlled modal.
 *
 * showModal() gives the browser's own focus containment (the page behind becomes inert),
 * top layer, ::backdrop and Esc handling. On top of that this hook:
 * - moves focus into the dialog ([autofocus] first, else the first focusable element);
 * - reports every native close (Esc, back gesture, light dismiss) through onClose, so the
 *   `open` prop stays the single source of truth;
 * - returns focus to the element that had it before opening, when the browser has not.
 */
export function createModal(opts: ModalOptions) {
  let opener: HTMLElement | null = null;

  const restoreFocus = () => {
    const active = document.activeElement;
    const dlg = opts.dialog();
    const lost = !active || active === document.body || (dlg?.contains(active) ?? false);
    if (opener && opener.isConnected && lost) opener.focus();
    opener = null;
  };

  createEffect(() => {
    const dlg = opts.dialog();
    if (!dlg) return;
    if (opts.open() && !dlg.open) {
      opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      dlg.showModal();
      if (!dlg.contains(document.activeElement)) {
        const target = dlg.querySelector<HTMLElement>("[autofocus]") ?? dlg.querySelector<HTMLElement>(FOCUSABLE);
        target?.focus();
      }
    } else if (!opts.open() && dlg.open) {
      dlg.close();
    }
  });

  onMount(() => {
    const dlg = opts.dialog();
    if (!dlg) return;

    const onCloseEvent = () => {
      if (opts.open()) opts.onClose();
      restoreFocus();
    };
    dlg.addEventListener("close", onCloseEvent);

    // Light dismiss. Test the pointer position, not the event target: the <dialog> is also the
    // target for its own padding. Press and release must both happen outside.
    let pressedOutside = false;
    const outside = (e: PointerEvent) => {
      const r = dlg.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    const onDown = (e: PointerEvent) => {
      pressedOutside = outside(e);
    };
    const onUp = (e: PointerEvent) => {
      if (opts.lightDismiss && pressedOutside && outside(e)) dlg.close();
      pressedOutside = false;
    };
    dlg.addEventListener("pointerdown", onDown);
    dlg.addEventListener("pointerup", onUp);

    onCleanup(() => {
      dlg.removeEventListener("close", onCloseEvent);
      dlg.removeEventListener("pointerdown", onDown);
      dlg.removeEventListener("pointerup", onUp);
      if (dlg.open) dlg.close();
    });
  });
}
