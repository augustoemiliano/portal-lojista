/**
 * Types for the access routes of docs/api/openapi.yaml (OpenAPI 3.1, v0.1.0).
 * Written by hand from the contract; keep them in sync when the contract changes.
 */

/** RFC 7807 problem. Extra members may appear (e.g. `merchant_status`). */
export type Problem = {
  type: string;
  title: string;
  status: number;
  detail?: string;
  instance?: string;
  errors?: { field: string; message: string }[];
  merchant_status?: MerchantStatus;
};

export type MerchantStatus = "under_review" | "active" | "rejected";
export type Role = "merchant" | "backoffice";

export type Me = {
  user: { id: string; name: string; email: string; position?: string | null };
  role: Role;
  merchant?: { id: string; store_name: string; cnpj: string; status: MerchantStatus } | null;
  csrf_token: string;
  session_expires_at?: string;
};

export type LoginRequest = { email: string; password: string; remember_me?: boolean };

export type MonthlyCardVolume = "up_to_20k" | "from_20k_to_50k" | "from_50k_to_100k" | "over_100k";

export type Signup = {
  id: string;
  status: "pending_store" | "under_review";
  owner_name: string;
  email: string;
  store: { cnpj: string; store_name: string; monthly_card_volume: MonthlyCardVolume } | null;
  expires_at: string | null;
};

export type StartSignupRequest = { owner_name: string; email: string; password: string };
export type CompleteSignupRequest = {
  cnpj: string;
  store_name: string;
  monthly_card_volume: MonthlyCardVolume;
  terms_accepted: true;
};

/** Problem `type` URIs the portal reacts to. */
export const PROBLEM = {
  invalidCredentials: "https://portal-lojista.example/problems/invalid-credentials",
  merchantNotActive: "https://portal-lojista.example/problems/merchant-not-active",
  resetTokenInvalid: "https://portal-lojista.example/problems/reset-token-invalid",
  rateLimited: "https://portal-lojista.example/problems/rate-limited",
  csrfFailed: "https://portal-lojista.example/problems/csrf-failed",
  validation: "https://portal-lojista.example/problems/validation",
} as const;
