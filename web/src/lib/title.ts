import { createEffect } from "solid-js";
import { PRODUCT_NAME } from "../components/Logo";

/** Sets the document title as "<page> · Portal do Lojista". */
export function usePageTitle(title: string) {
  createEffect(() => {
    document.title = `${title} · ${PRODUCT_NAME}`;
  });
}
