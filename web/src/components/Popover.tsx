import { createSignal, createUniqueId, Show, type JSX } from "solid-js";
import { placeNear } from "../lib/position";

export type PopoverTriggerProps = {
  ref: (el: HTMLButtonElement) => void;
  popovertarget: string;
  "aria-expanded": "true" | "false";
};

/**
 * Click-to-open panel for extra information (a toggletip), in the top layer with popover="auto".
 * Esc and outside click close it; the trigger reports aria-expanded. The panel sits right after
 * the trigger so reading order reaches it once open.
 */
export function Popover(props: {
  title?: string;
  children: JSX.Element;
  trigger: (props: PopoverTriggerProps) => JSX.Element;
}) {
  const id = `pop-${createUniqueId()}`;
  const [open, setOpen] = createSignal(false);
  let panel!: HTMLDivElement;
  let trigger: HTMLButtonElement | undefined;

  const triggerProps: PopoverTriggerProps = {
    ref: (el) => (trigger = el),
    popovertarget: id,
    get "aria-expanded"() {
      return open() ? "true" : "false";
    },
  };

  return (
    <>
      {props.trigger(triggerProps)}
      <div
        ref={panel}
        id={id}
        class="pop"
        popover="auto"
        onToggle={(e) => {
          const isOpen = (e as ToggleEvent).newState === "open";
          setOpen(isOpen);
          if (isOpen && trigger) placeNear(panel, trigger, "bottom-start");
        }}
      >
        <Show when={props.title}>
          <h3>{props.title}</h3>
        </Show>
        {props.children}
      </div>
    </>
  );
}
