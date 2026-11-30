import { createUniqueId, For } from "solid-js";

export type SegmentOption<T extends string> = { value: T; label: string; disabled?: boolean };

export type SegmentedControlProps<T extends string> = {
  label: string;
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  name?: string;
};

const NEXT_KEYS = new Set(["ArrowRight", "ArrowDown"]);
const PREV_KEYS = new Set(["ArrowLeft", "ArrowUp"]);

/**
 * Index of the option a key press moves to, skipping disabled options and wrapping around.
 * Returns -1 when the key does not move the selection.
 */
export function nextIndex(key: string, current: number, disabled: boolean[]): number {
  const n = disabled.length;
  const enabled = disabled.map((d, i) => (d ? -1 : i)).filter((i) => i >= 0);
  if (enabled.length === 0) return -1;
  if (key === "Home") return enabled[0] ?? -1;
  if (key === "End") return enabled[enabled.length - 1] ?? -1;
  const step = NEXT_KEYS.has(key) ? 1 : PREV_KEYS.has(key) ? -1 : 0;
  if (step === 0) return -1;
  for (let k = 1; k <= n; k++) {
    const i = (((current + step * k) % n) + n) % n;
    if (!disabled[i]) return i;
  }
  return -1;
}

/**
 * A group of native radios styled as segments. Only the checked radio is in the tab order;
 * arrows, Home and End move and select, like a native radio group, in every browser.
 */
export function SegmentedControl<T extends string>(props: SegmentedControlProps<T>) {
  const name = props.name ?? `seg-${createUniqueId()}`;
  let group!: HTMLDivElement;

  const onKeyDown = (e: KeyboardEvent) => {
    const current = props.options.findIndex((o) => o.value === props.value);
    const target = nextIndex(
      e.key,
      current,
      props.options.map((o) => !!o.disabled),
    );
    if (target < 0) return;
    e.preventDefault();
    const option = props.options[target];
    if (!option) return;
    if (option.value !== props.value) props.onChange(option.value);
    group.querySelectorAll<HTMLInputElement>("input")[target]?.focus();
  };

  return (
    <div class="seg" role="radiogroup" aria-label={props.label} ref={group} onKeyDown={onKeyDown}>
      <For each={props.options}>
        {(o) => (
          <label>
            <input
              type="radio"
              name={name}
              value={o.value}
              checked={o.value === props.value}
              disabled={o.disabled}
              onChange={() => props.onChange(o.value)}
            />
            <span>{o.label}</span>
          </label>
        )}
      </For>
    </div>
  );
}
