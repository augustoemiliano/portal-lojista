import { afterEach, describe, expect, it, vi } from "vitest";
import { empty, json, problem, stubFetch } from "../test/fetch";
import { ApiError, request, setApiHandlers, setCsrfToken } from "./client";

afterEach(() => {
  vi.unstubAllGlobals();
  setCsrfToken(null);
  setApiHandlers({ unauthorized: () => undefined, unavailable: () => undefined });
});

describe("request", () => {
  it("sends JSON with the session cookie and no token header when there is none", async () => {
    const calls = stubFetch(json(200, { ok: true }));
    await request("POST", "/v1/session", { body: { email: "a@b.co" } });
    expect(calls[0]?.headers["Content-Type"]).toBe("application/json");
    expect(calls[0]?.headers["X-CSRF-Token"]).toBeUndefined();
    expect(calls[0]?.body).toEqual({ email: "a@b.co" });
  });

  it("sends the in-memory CSRF token on unsafe methods only", async () => {
    setCsrfToken("tok123");
    const calls = stubFetch(empty(204), json(200, {}));
    await request("DELETE", "/v1/session", { authenticated: true });
    await request("GET", "/v1/me", { authenticated: true });
    expect(calls[0]?.headers["X-CSRF-Token"]).toBe("tok123");
    expect(calls[1]?.headers["X-CSRF-Token"]).toBeUndefined();
  });

  it("turns a problem into ApiError with the field errors", async () => {
    stubFetch(
      problem(422, {
        type: "https://portal-lojista.example/problems/validation",
        title: "Confira os campos",
        errors: [
          { field: "cnpj", message: "Este CNPJ não é válido." },
          { field: "store_name", message: "Digite o nome da loja." },
        ],
      }),
    );
    const err = await request("PUT", "/v1/signups/x/store", { body: {} }).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect((err as ApiError).status).toBe(422);
    expect((err as ApiError).fieldErrors).toEqual({ cnpj: "Este CNPJ não é válido.", store_name: "Digite o nome da loja." });
  });

  it("reports 401 only on authenticated routes, and 503 everywhere", async () => {
    const unauthorized = vi.fn();
    const unavailable = vi.fn();
    setApiHandlers({ unauthorized, unavailable });
    stubFetch(
      problem(401, { type: "x", title: "E-mail ou senha incorretos" }),
      problem(401, { type: "x", title: "Sua sessão expirou" }),
      problem(503, { type: "x", title: "O portal está fora do ar" }),
    );
    await request("POST", "/v1/session", { body: {} }).catch(() => undefined);
    expect(unauthorized).not.toHaveBeenCalled();
    await request("GET", "/v1/me", { authenticated: true }).catch(() => undefined);
    expect(unauthorized).toHaveBeenCalledTimes(1);
    await request("POST", "/v1/signups", { body: {} }).catch(() => undefined);
    expect(unavailable).toHaveBeenCalledTimes(1);
  });

  it("maps a network failure to status 0", async () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))));
    const err = (await request("GET", "/v1/me").catch((e: unknown) => e)) as ApiError;
    expect(err.isNetwork).toBe(true);
  });
});
