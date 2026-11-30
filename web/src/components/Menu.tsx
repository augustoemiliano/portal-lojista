import { createSignal, createUniqueId, For, Show, type JSX } from "solid-js";
import { Icon, type IconName } from "./Icon";
import { placeNear } from "../lib/position";

export type MenuItem = {
  label: string;
  icon?: IconName;
  disabled?: boolean;
  onSelect: () => void;
};

export type MenuTriggerProps = {
  ref: (el: HTMLButtonElement) => void;
  id: string;
  popovertarget: string;
  "aria-haspopup": "menu";
  "aria-expanded": "true" | "false";
  onClick: (e: MouseEvent) => void;
  onKeyDown: (e: KeyboardEvent) => void;
};

export type MenuProps = {
  items: MenuItem[];
  /** Optional heading inside the menu (for example, who is signed in). */
  head?: JSX.Element;
  trigger: (props: MenuTriggerProps) => JSX.Element;
};

/**
 * Action menu in the top layer (popover="auto"): light dismiss and Esc come from the browser,
 * and focus goes back to the trigger on close. Arrows, Home and End move between items.
 * Opening from the keyboard focuses the first item; opening with the pointer does not.
 */
export function Menu(props: MenuProps) {
  const uid = createUniqueId();
  const menuId = `menu-${uid}`;
  const triggerId = `menu-trigger-${uid}`;
  const [open, setOpen] = createSignal(false);
  let menu!: HTMLDivElement;
  let trigger: HTMLButtonElement | undefined;
  let focusFirstOnOpen = false;

  const items = () => Array.from(menu.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not(:disabled)'));

  const focusItem = (which: "first" | "last" | 1 | -1) => {
    const list = items();
    if (list.length === 0) return;
    if (which === "first") return list[0]?.focus();
    if (which === "last") return list[list.length - 1]?.focus();
    const i = list.indexOf(document.activeElement as HTMLButtonElement);
    const next = (i + which + list.length) % list.length;
    list[next]?.focus();
  };

  const onToggle = (e: Event) => {
    const isOpen = (e as ToggleEvent).newState === "open";
    setOpen(isOpen);
    if (!isOpen || !trigger) return;
    placeNear(menu, trigger, "bottom-start");
    if (focusFirstOnOpen) focusItem("first");
    focusFirstOnOpen = false;
  };

  const onMenuKeyDown = (e: KeyboardEvent) => {
    const keys: Record<string, () => void> = {
      ArrowDown: () => focusItem(1),
      ArrowUp: () => focusItem(-1),
      Home: () => focusItem("first"),
      End: () => focusItem("last"),
    };
    const action = keys[e.key];
    if (action) {
      e.preventDefault();
      action();
    } else if (e.key === "Tab") {
      // Leave the menu: close it and let Tab move on from the trigger.
      menu.hidePopover();
    }
  };

  const select = (item: MenuItem) => {
    trigger?.focus();
    menu.hidePopover();
    item.onSelect();
  };

  const triggerProps: MenuTriggerProps = {
    ref: (el) => (trigger = el),
    id: triggerId,
    popovertarget: menuId,
    "aria-haspopup": "menu",
    get "aria-expanded"() {
      return open() ? "true" : "false";
    },
    // A click with detail 0 came from the keyboard (Enter or Space).
    onClick: (e) => (focusFirstOnOpen = e.detail === 0),
    onKeyDown: (e) => {
      if (e.key !== "ArrowDown") return;
      e.preventDefault();
      if (open()) focusItem("first");
      else {
        focusFirstOnOpen = true;
        menu.showPopover();
      }
    },
  };

  return (
    <>
      {props.trigger(triggerProps)}
      <div ref={menu} id={menuId} class="menu" popover="auto" onToggle={onToggle}>
        <Show when={props.head}>
          <div class="menu-head">{props.head}</div>
        </Show>
        <div role="menu" aria-labelledby={triggerId} onKeyDown={onMenuKeyDown}>
          <For each={props.items}>
            {(item) => (
              <button
                type="button"
                role="menuitem"
                tabindex="-1"
                class="menu-item"
                disabled={item.disabled}
                onClick={() => select(item)}
              >
                <Show when={item.icon}>{(name) => <Icon name={name()} />}</Show>
                {item.label}
              </button>
            )}
          </For>
        </div>
      </div>
    </>
  );
}
