/**
 * Development-only mock of the access routes of docs/api/openapi.yaml.
 *
 * The core has no HTTP server yet, so `npm run dev` answers `/v1/*` here, following the
 * contract: same status codes, RFC 7807 problems with `errors[].field`, the
 * `__Host-session` HttpOnly cookie, the CSRF synchronizer token and the Origin check.
 * It is a Vite plugin with `apply: "serve"`: it never reaches a production build.
 * Set PORTAL_API_URL (e.g. http://localhost:8080) to proxy to a running core instead.
 *
 * Fictional accounts (the contract's own examples):
 * - carla@ateliecarla.com.br / Portal2026   → active merchant
 * - helena@trigobom.example / TrigoBom2026  → sign-up under review (403 merchant-not-active)
 * - any e-mail starting with "limite@"      → 429 rate-limited
 * - any e-mail starting with "fora@"        → 503 service-unavailable
 */
import type { Connect, Plugin } from "vite";

type Req = Connect.IncomingMessage;
type Res = Parameters<Connect.NextHandleFunction>[1];

type Merchant = { id: string; store_name: string; cnpj: string; status: "under_review" | "active" | "rejected" };
type User = { id: string; name: string; email: string; password: string; merchant: Merchant };
type Session = { email: string; csrf: string; idleUntil: number };
type Draft = { id: string; owner_name: string; email: string; password: string; expiresAt: number; done: boolean };

const P = "https://portal-lojista.example/problems/";
const LATENCY_MS = 450;
const IDLE_MS = 30 * 60 * 1000;

const users = new Map<string, User>([
  [
    "carla@ateliecarla.com.br",
    {
      id: "usr_carla",
      name: "Carla Mendes",
      email: "carla@ateliecarla.com.br",
      password: "Portal2026",
      merchant: { id: "mer_03", store_name: "Ateliê Carla", cnpj: "12345678000190", status: "active" },
    },
  ],
  [
    "helena@trigobom.example",
    {
      id: "usr_helena",
      name: "Helena Duarte",
      email: "helena@trigobom.example",
      password: "TrigoBom2026",
      merchant: { id: "mer_09", store_name: "Padaria Trigo Bom", cnpj: "45987321000110", status: "under_review" },
    },
  ],
]);
const sessions = new Map<string, Session>();
const drafts = new Map<string, Draft>();
const resetTokens = new Map<string, { email: string; expiresAt: number }>();

const random = (bytes: number) => {
  const b = new Uint8Array(bytes);
  globalThis.crypto.getRandomValues(b);
  return btoa(String.fromCharCode(...b)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
};
const isEmail = (v: unknown): v is string => typeof v === "string" && v.length <= 254 && /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(v);
const strongPassword = (v: unknown): v is string =>
  typeof v === "string" && v.length >= 8 && v.length <= 128 && /\d/.test(v) && /[A-ZÀ-Ý]/.test(v);
const VOLUMES = ["up_to_20k", "from_20k_to_50k", "from_50k_to_100k", "over_100k"];

function cnpjValid(cnpj: string): boolean {
  if (!/^\d{14}$/.test(cnpj) || /^(\d)\1{13}$/.test(cnpj)) return false;
  const digit = (len: number) => {
    const weights = len === 12 ? [5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2] : [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    const sum = weights.reduce((acc, w, i) => acc + w * Number(cnpj[i]), 0);
    const r = sum % 11;
    return r < 2 ? 0 : 11 - r;
  };
  return digit(12) === Number(cnpj[12]) && digit(13) === Number(cnpj[13]);
}

function send(res: Res, status: number, body?: unknown, headers: Record<string, string | string[]> = {}) {
  for (const [k, v] of Object.entries(headers)) res.setHeader(k, v);
  if (body === undefined) {
    res.statusCode = status;
    res.end();
    return;
  }
  const isProblem = status >= 400;
  res.setHeader("Content-Type", isProblem ? "application/problem+json" : "application/json");
  res.statusCode = status;
  res.end(JSON.stringify(body));
}

const problem = (res: Res, status: number, type: string, title: string, extra: Record<string, unknown> = {}, headers = {}) =>
  send(res, status, { type: P + type, title, status, ...extra }, headers);

const validation = (res: Res, errors: { field: string; message: string }[]) =>
  problem(res, 422, "validation", "Confira os campos", { errors });

function cookie(req: Req, name: string): string | null {
  for (const part of (req.headers.cookie ?? "").split(";")) {
    const [k, ...v] = part.trim().split("=");
    if (k === name) return v.join("=");
  }
  return null;
}

function sessionOf(req: Req): [string, Session] | null {
  const id = cookie(req, "__Host-session");
  const s = id ? sessions.get(id) : undefined;
  if (!id || !s) return null;
  if (Date.now() > s.idleUntil) {
    sessions.delete(id);
    return null;
  }
  s.idleUntil = Date.now() + IDLE_MS;
  return [id, s];
}

function me(user: User, csrf: string) {
  return {
    user: { id: user.id, name: user.name, email: user.email, position: null },
    role: "merchant",
    merchant: user.merchant,
    csrf_token: csrf,
    session_expires_at: new Date(Date.now() + 12 * 3600 * 1000).toISOString(),
  };
}

async function readJson(req: Req): Promise<Record<string, unknown> | null> {
  const chunks: Uint8Array[] = [];
  for await (const chunk of req as AsyncIterable<Uint8Array>) chunks.push(chunk);
  const text = new TextDecoder().decode(Buffer.concat(chunks));
  if (!text) return {};
  try {
    const v: unknown = JSON.parse(text);
    return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

/** Unauthenticated unsafe routes check Origin against the dev server itself. */
function originAllowed(req: Req): boolean {
  const origin = req.headers.origin;
  return typeof origin === "string" && origin === `http://${req.headers.host}`;
}

function specialEmail(res: Res, email: unknown): boolean {
  if (typeof email !== "string") return false;
  if (email.startsWith("limite@")) {
    problem(res, 429, "rate-limited", "Muitas tentativas", { detail: "Tente de novo em alguns minutos." }, { "Retry-After": "120" });
    return true;
  }
  if (email.startsWith("fora@")) {
    problem(res, 503, "service-unavailable", "O portal está fora do ar", { detail: "Tente de novo em alguns minutos." }, { "Retry-After": "60" });
    return true;
  }
  return false;
}

async function handle(req: Req, res: Res) {
  const url = new URL(req.url ?? "/", "http://mock");
  const method = req.method ?? "GET";
  const unsafe = method !== "GET" && method !== "HEAD";
  const path = url.pathname;

  // ---- session
  if (path === "/v1/session" && method === "POST") {
    if (!originAllowed(req)) return problem(res, 403, "csrf-failed", "Requisição recusada", { detail: "Recarregue a página e tente de novo." });
    const body = await readJson(req);
    if (!body) return validation(res, [{ field: "email", message: "Envie e-mail e senha." }]);
    if (specialEmail(res, body.email)) return;
    const errors = [];
    if (!isEmail(body.email)) errors.push({ field: "email", message: "Digite um e-mail válido, como voce@sualoja.com.br." });
    if (typeof body.password !== "string" || !body.password || body.password.length > 128)
      errors.push({ field: "password", message: "Digite sua senha." });
    if (errors.length) return validation(res, errors);
    const user = users.get(String(body.email).toLowerCase());
    if (!user || user.password !== body.password) return problem(res, 401, "invalid-credentials", "E-mail ou senha incorretos");
    if (user.merchant.status !== "active") {
      return problem(res, 403, "merchant-not-active", "Seu cadastro está em análise", {
        detail: "Avisamos por e-mail assim que ele for aprovado.",
        merchant_status: user.merchant.status,
      });
    }
    const id = random(32);
    const csrf = random(18);
    sessions.set(id, { email: user.email, csrf, idleUntil: Date.now() + IDLE_MS });
    const maxAge = body.remember_me === true ? `; Max-Age=${30 * 24 * 3600}` : "";
    return send(res, 200, me(user, csrf), { "Set-Cookie": `__Host-session=${id}; HttpOnly; Secure; SameSite=Lax; Path=/${maxAge}` });
  }

  if (path === "/v1/session" && method === "DELETE") {
    const s = sessionOf(req);
    if (!s) return problem(res, 401, "unauthenticated", "Sua sessão expirou", { detail: "Entre de novo para continuar." });
    if (req.headers["x-csrf-token"] !== s[1].csrf)
      return problem(res, 403, "csrf-failed", "Requisição recusada", { detail: "Recarregue a página e tente de novo." });
    sessions.delete(s[0]);
    return send(res, 204, undefined, { "Set-Cookie": "__Host-session=; Max-Age=0; HttpOnly; Secure; SameSite=Lax; Path=/" });
  }

  if (path === "/v1/me" && method === "GET") {
    const s = sessionOf(req);
    const user = s ? users.get(s[1].email) : undefined;
    if (!s || !user) return problem(res, 401, "unauthenticated", "Sua sessão expirou", { detail: "Entre de novo para continuar." });
    return send(res, 200, me(user, s[1].csrf));
  }

  // ---- password reset
  if (path === "/v1/password-resets" && method === "POST") {
    if (!originAllowed(req)) return problem(res, 403, "csrf-failed", "Requisição recusada");
    const body = await readJson(req);
    if (specialEmail(res, body?.email)) return;
    if (!body || !isEmail(body.email)) return validation(res, [{ field: "email", message: "Digite um e-mail válido, como voce@sualoja.com.br." }]);
    const user = users.get(body.email.toLowerCase());
    if (user) {
      for (const [t, v] of resetTokens) if (v.email === user.email) resetTokens.delete(t);
      const token = random(32);
      resetTokens.set(token, { email: user.email, expiresAt: Date.now() + 30 * 60 * 1000 });
      // Stands in for the e-mail. Printed in the dev server terminal only.
      console.info(`[mock-api] reset link for ${user.email}: http://${req.headers.host}/recuperar-senha#token=${token}`);
    }
    return send(res, 202);
  }

  if (path === "/v1/password-resets/confirmation" && method === "POST") {
    if (!originAllowed(req)) return problem(res, 403, "csrf-failed", "Requisição recusada");
    const body = await readJson(req);
    const entry = typeof body?.token === "string" ? resetTokens.get(body.token) : undefined;
    if (!body || !entry || Date.now() > entry.expiresAt) {
      return problem(res, 410, "reset-token-invalid", "Este link não vale mais", {
        detail: "Peça um link novo. Ele vale por 30 minutos e só pode ser usado uma vez.",
      });
    }
    if (!strongPassword(body.new_password))
      return validation(res, [{ field: "new_password", message: "A senha precisa ter 8 caracteres ou mais, 1 número e 1 letra maiúscula." }]);
    const user = users.get(entry.email);
    if (user) user.password = body.new_password;
    resetTokens.delete(body.token as string);
    for (const [id, s] of sessions) if (s.email === entry.email) sessions.delete(id);
    return send(res, 204);
  }

  // ---- sign-up
  if (path === "/v1/signups" && method === "POST") {
    if (!originAllowed(req)) return problem(res, 403, "csrf-failed", "Requisição recusada");
    const body = await readJson(req);
    if (specialEmail(res, body?.email)) return;
    const errors = [];
    const name = typeof body?.owner_name === "string" ? body.owner_name.trim() : "";
    if (name.length < 3 || name.length > 120) errors.push({ field: "owner_name", message: "Digite seu nome completo." });
    if (!isEmail(body?.email)) errors.push({ field: "email", message: "Digite um e-mail válido, como voce@sualoja.com.br." });
    if (!strongPassword(body?.password))
      errors.push({ field: "password", message: "A senha precisa ter 8 caracteres ou mais, 1 número e 1 letra maiúscula." });
    if (errors.length) return validation(res, errors);
    const id = `sgn_${random(15)}`;
    const expiresAt = Date.now() + 24 * 3600 * 1000;
    drafts.set(id, { id, owner_name: name, email: String(body?.email), password: String(body?.password), expiresAt, done: false });
    return send(res, 201, { id, status: "pending_store", owner_name: name, email: body?.email, store: null, expires_at: new Date(expiresAt).toISOString() });
  }

  const storeMatch = /^\/v1\/signups\/([^/]+)\/store$/.exec(path);
  if (storeMatch && method === "PUT") {
    if (!originAllowed(req)) return problem(res, 403, "csrf-failed", "Requisição recusada");
    const draft = drafts.get(decodeURIComponent(storeMatch[1] ?? ""));
    if (!draft || draft.done || Date.now() > draft.expiresAt) return problem(res, 404, "not-found", "Não encontrado");
    const body = (await readJson(req)) ?? {};
    const errors = [];
    const cnpj = typeof body.cnpj === "string" ? body.cnpj : "";
    if (!cnpjValid(cnpj)) errors.push({ field: "cnpj", message: "Este CNPJ não é válido. Confira os números." });
    const store = typeof body.store_name === "string" ? body.store_name.trim() : "";
    if (store.length < 2 || store.length > 120) errors.push({ field: "store_name", message: "Digite o nome da loja." });
    if (typeof body.monthly_card_volume !== "string" || !VOLUMES.includes(body.monthly_card_volume))
      errors.push({ field: "monthly_card_volume", message: "Escolha uma das faixas." });
    if (body.terms_accepted !== true) errors.push({ field: "terms_accepted", message: "Marque que aceita os termos para criar a conta." });
    if (errors.length) return validation(res, errors);
    draft.done = true;
    if (!users.has(draft.email.toLowerCase())) {
      users.set(draft.email.toLowerCase(), {
        id: `usr_${random(6)}`,
        name: draft.owner_name,
        email: draft.email,
        password: draft.password,
        merchant: { id: `mer_${random(6)}`, store_name: store, cnpj, status: "under_review" },
      });
    }
    return send(res, 200, {
      id: draft.id,
      status: "under_review",
      owner_name: draft.owner_name,
      email: draft.email,
      store: { cnpj, store_name: store, monthly_card_volume: body.monthly_card_volume },
      expires_at: null,
    });
  }

  // Authenticated routes not mocked yet: answer as the contract would without a session.
  if (unsafe || !sessionOf(req)) return problem(res, 401, "unauthenticated", "Sua sessão expirou", { detail: "Entre de novo para continuar." });
  return problem(res, 404, "not-found", "Não encontrado");
}

export function mockApi(): Plugin {
  return {
    name: "portal-mock-api",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use("/v1", (req, res, next) => {
        // Connect strips the mount path; put it back so the handler sees contract paths.
        req.url = `/v1${req.url ?? ""}`;
        setTimeout(() => {
          handle(req, res).catch((err: unknown) => next(err));
        }, LATENCY_MS);
      });
      server.config.logger.info("  [mock-api] /v1 answered by the dev mock (docs/api/openapi.yaml)");
    },
  };
}
