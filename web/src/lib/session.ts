import { createSignal } from "solid-js";
import { setCsrfToken } from "../api/client";
import type { Me } from "../api/types";

/**
 * Who is signed in, kept in memory only. The session itself is the HttpOnly cookie set by
 * the core; reloading the page asks `GET /v1/me` again.
 */
const [me, setMeSignal] = createSignal<Me | null>(null);

export function setSession(next: Me | null) {
  setMeSignal(next);
  setCsrfToken(next?.csrf_token ?? null);
}

export { me };
