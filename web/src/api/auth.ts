import { request } from "./client";
import type { CompleteSignupRequest, LoginRequest, Me, Signup, StartSignupRequest } from "./types";

/** Access routes of the contract. Every call goes to the core; nothing is decided here. */

export const login = (body: LoginRequest) => request<Me>("POST", "/v1/session", { body });

export const logout = () => request<void>("DELETE", "/v1/session", { authenticated: true });

export const getMe = () => request<Me>("GET", "/v1/me", { authenticated: true });

export const requestPasswordReset = (email: string) =>
  request<void>("POST", "/v1/password-resets", { body: { email } });

export const confirmPasswordReset = (token: string, newPassword: string) =>
  request<void>("POST", "/v1/password-resets/confirmation", { body: { token, new_password: newPassword } });

export const startSignup = (body: StartSignupRequest) => request<Signup>("POST", "/v1/signups", { body });

export const completeSignup = (signupId: string, body: CompleteSignupRequest) =>
  request<Signup>("PUT", `/v1/signups/${encodeURIComponent(signupId)}/store`, { body });
