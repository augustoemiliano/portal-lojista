import { createSignal, createUniqueId, Show, type JSX } from "solid-js";
import { createModal } from "../lib/modal";

export type DialogProps = {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: JSX.Element;
  /** Buttons in the footer. Put `autofocus` on the safe action. */
  actions?: JSX.Element;
  children?: JSX.Element;
  /** Close when the user clicks outside. Off by default for confirmations. */
  lightDismiss?: boolean;
};

/** Modal dialog on the native <dialog> element (prototype: .dlg). */
export function Dialog(props: DialogProps) {
  const [dialog, setDialog] = createSignal<HTMLDialogElement>();
  const titleId = `dlg-${createUniqueId()}`;

  createModal({
    dialog,
    open: () => props.open,
    onClose: () => props.onClose(),
    lightDismiss: props.lightDismiss ?? false,
  });

  return (
    <dialog class="dlg" ref={setDialog} aria-labelledby={titleId}>
      <h2 id={titleId}>{props.title}</h2>
      <Show when={props.description || props.children}>
        <div class="dlg-body">
          {props.description}
          {props.children}
        </div>
      </Show>
      <Show when={props.actions}>
        <div class="dlg-actions">{props.actions}</div>
      </Show>
    </dialog>
  );
}
