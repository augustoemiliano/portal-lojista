import type { Problem } from "./types";

/**
 * HTTP client for the core API (docs/api/openapi.yaml).
 *
 * - Same origin, cookie session (`__Host-session`, HttpOnly): no token is ever stored by JS.
 * - The CSRF synchronizer token from `Me.csrf_token` lives only in memory and goes in
 *   `X-CSRF-Token` on unsafe methods.
 * - Errors arrive as RFC 7807 problems and are thrown as `ApiError`.
 * - 401 on an authenticated route and 503 anywhere are reported to the app through
 *   `setApiHandlers`, which sends the user to the right page.
 */

export class ApiError extends Error {
  readonly status: number;
  readonly problem: Problem | null;

  constructor(status: number, problem: Problem | null) {
    super(problem?.title ?? (status === 0 ? "network error" : `HTTP ${status}`));
    this.name = "ApiError";
    this.status = status;
    this.problem = problem;
  }

  /** `errors[].field` → message, so each form can show the message next to its field. */
  get fieldErrors(): Record<string, string> {
    const out: Record<string, string> = {};
    for (const e of this.problem?.errors ?? []) {
      if (!(e.field in out)) out[e.field] = e.message;
    }
    return out;
  }

  /** Network failure: no response from the server. */
  get isNetwork(): boolean {
    return this.status === 0;
  }
}

type Handlers = { unauthorized: () => void; unavailable: () => void };
let handlers: Handlers = { unauthorized: () => undefined, unavailable: () => undefined };
let csrfToken: string | null = null;

export function setApiHandlers(next: Handlers) {
  handlers = next;
}

export function setCsrfToken(token: string | null) {
  csrfToken = token;
}

const UNSAFE = new Set(["POST", "PUT", "PATCH", "DELETE"]);

export type RequestOptions = {
  body?: unknown;
  /**
   * The route needs a session. A 401 then means "session gone" and triggers the
   * unauthorized handler. Off for login, where 401 means wrong credentials.
   */
  authenticated?: boolean;
  signal?: AbortSignal;
};

export async function request<T>(method: string, path: string, opts: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: "application/json, application/problem+json" };
  if (opts.body !== undefined) headers["Content-Type"] = "application/json";
  if (UNSAFE.has(method) && csrfToken) headers["X-CSRF-Token"] = csrfToken;

  let res: Response;
  try {
    res = await fetch(path, {
      method,
      headers,
      credentials: "same-origin",
      ...(opts.body !== undefined ? { body: JSON.stringify(opts.body) } : {}),
      ...(opts.signal ? { signal: opts.signal } : {}),
    });
  } catch (err) {
    if (err instanceof DOMException && err.name === "AbortError") throw err;
    throw new ApiError(0, null);
  }

  if (res.ok) {
    if (res.status === 204 || res.status === 202) return undefined as T;
    return (await res.json()) as T;
  }

  const problem = await readProblem(res);
  if (res.status === 503) handlers.unavailable();
  if (res.status === 401 && opts.authenticated) handlers.unauthorized();
  throw new ApiError(res.status, problem);
}

async function readProblem(res: Response): Promise<Problem | null> {
  const type = res.headers.get("Content-Type") ?? "";
  if (!type.includes("json")) return null;
  try {
    const body: unknown = await res.json();
    if (body && typeof body === "object" && "title" in body && "status" in body) return body as Problem;
  } catch {
    /* not a problem document */
  }
  return null;
}
