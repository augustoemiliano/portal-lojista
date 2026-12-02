import { vi } from "vitest";

export type Call = { method: string; url: string; headers: Record<string, string>; body: unknown };

/** Replaces fetch with a queue of canned responses and records every call. */
export function stubFetch(...responses: Response[]) {
  const calls: Call[] = [];
  const fn = vi.fn(async (url: string, init: RequestInit = {}) => {
    calls.push({
      method: init.method ?? "GET",
      url,
      headers: (init.headers ?? {}) as Record<string, string>,
      body: typeof init.body === "string" ? JSON.parse(init.body) : undefined,
    });
    const next = responses.shift();
    if (!next) throw new TypeError("no more stubbed responses");
    return next;
  });
  vi.stubGlobal("fetch", fn);
  return calls;
}

export const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

export const problem = (status: number, body: Record<string, unknown>) =>
  new Response(JSON.stringify({ status, ...body }), { status, headers: { "Content-Type": "application/problem+json" } });

export const empty = (status: number) => new Response(null, { status });

export const ME = {
  user: { id: "usr_carla", name: "Carla Mendes", email: "carla@ateliecarla.com.br", position: null },
  role: "merchant",
  merchant: { id: "mer_03", store_name: "Ateliê Carla", cnpj: "12345678000190", status: "active" },
  csrf_token: "kG7vQ2nZ8xW1pL4tR9sY6cH3",
  session_expires_at: "2026-12-25T09:00:00-03:00",
};
