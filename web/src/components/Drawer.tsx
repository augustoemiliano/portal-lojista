import { createSignal, type JSX } from "solid-js";
import { createModal } from "../lib/modal";
import { Icon } from "./Icon";

export type DrawerProps = {
  open: boolean;
  onClose: () => void;
  label: string;
  /** Left side of the header (usually the logo). */
  head?: JSX.Element;
  children: JSX.Element;
};

/** Side drawer for the menu on small screens: a modal <dialog> that closes on Esc and outside click. */
export function Drawer(props: DrawerProps) {
  const [dialog, setDialog] = createSignal<HTMLDialogElement>();

  createModal({ dialog, open: () => props.open, onClose: () => props.onClose(), lightDismiss: true });

  return (
    <dialog class="drawer" ref={setDialog} aria-label={props.label}>
      <div class="drawer-head">
        {props.head}
        <button type="button" class="icon-btn" aria-label="Fechar menu" onClick={() => props.onClose()}>
          <Icon name="close" />
        </button>
      </div>
      {props.children}
    </dialog>
  );
}
