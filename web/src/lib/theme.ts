import { createSignal } from "solid-js";

export type Theme = "system" | "light" | "dark";

const [theme, setThemeSignal] = createSignal<Theme>("system");

/** Follows the system by default; "light" and "dark" force a theme through data-theme on <html>. */
export function setTheme(next: Theme) {
  setThemeSignal(next);
  const root = document.documentElement;
  if (next === "system") delete root.dataset["theme"];
  else root.dataset["theme"] = next;
}

export { theme };
