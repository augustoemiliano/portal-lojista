import { Route, Router } from "@solidjs/router";
import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import type { Component } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setCsrfToken } from "../api/client";
import { setSession } from "../lib/session";
import { empty, json, ME, problem, stubFetch } from "../test/fetch";
import { RecoverPassword } from "./RecoverPassword";
import { SignIn } from "./SignIn";
import { SignUp } from "./SignUp";

const mount = (page: Component, path = "/") => {
  window.history.replaceState(null, "", path);
  return render(() => (
    <Router>
      <Route path="*" component={page} />
    </Router>
  ));
};

const type = (label: string | RegExp, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });

beforeEach(() => setSession(null));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  setCsrfToken(null);
});

describe("SignIn", () => {
  it("checks the fields before calling the core", async () => {
    const calls = stubFetch();
    mount(SignIn);
    fireEvent.click(screen.getByRole("button", { name: "Entrar" }));
    expect(await screen.findByText("Digite um e-mail válido, como voce@sualoja.com.br.")).toBeTruthy();
    expect(screen.getByText("Digite sua senha.")).toBeTruthy();
    expect(screen.getByLabelText("E-mail").getAttribute("aria-invalid")).toBe("true");
    expect(calls).toHaveLength(0);
  });

  it("uses the right autocomplete and can show the password", () => {
    stubFetch();
    mount(SignIn);
    const pw = screen.getByLabelText("Senha") as HTMLInputElement;
    expect(pw.getAttribute("autocomplete")).toBe("current-password");
    expect(screen.getByLabelText("E-mail").getAttribute("autocomplete")).toBe("username");
    const toggle = screen.getByRole("button", { name: "Mostrar senha" });
    expect(pw.type).toBe("password");
    fireEvent.click(toggle);
    expect(pw.type).toBe("text");
    expect(toggle.getAttribute("aria-pressed")).toBe("true");
  });

  it("shows one message for wrong e-mail or password (401)", async () => {
    stubFetch(problem(401, { type: "https://portal-lojista.example/problems/invalid-credentials", title: "E-mail ou senha incorretos" }));
    mount(SignIn);
    type("E-mail", "carla@ateliecarla.com.br");
    type("Senha", "errada");
    fireEvent.click(screen.getByRole("button", { name: "Entrar" }));
    expect(await screen.findByRole("alert")).toHaveProperty("textContent", "E-mail ou senha incorretos. Confira os dois e tente de novo.");
  });

  it("shows the core's message when the store is under review (403)", async () => {
    stubFetch(
      problem(403, {
        type: "https://portal-lojista.example/problems/merchant-not-active",
        title: "Seu cadastro está em análise",
        detail: "Avisamos por e-mail assim que ele for aprovado.",
      }),
    );
    mount(SignIn);
    type("E-mail", "helena@trigobom.example");
    type("Senha", "TrigoBom2026");
    fireEvent.click(screen.getByRole("button", { name: "Entrar" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Seu cadastro está em análise");
    expect(alert.textContent).toContain("Avisamos por e-mail assim que ele for aprovado.");
  });

  it("puts the core's field errors (422) next to each field", async () => {
    stubFetch(problem(422, { type: "x", title: "Confira os campos", errors: [{ field: "email", message: "E-mail recusado pelo core." }] }));
    mount(SignIn);
    type("E-mail", "carla@ateliecarla.com.br");
    type("Senha", "x");
    fireEvent.click(screen.getByRole("button", { name: "Entrar" }));
    const msg = await screen.findByText("E-mail recusado pelo core.");
    expect(screen.getByLabelText("E-mail").getAttribute("aria-describedby")).toContain(msg.id);
  });

  it("logs in with the remember-me choice and leaves the page", async () => {
    const calls = stubFetch(json(200, ME));
    mount(SignIn, "/entrar");
    type("E-mail", "carla@ateliecarla.com.br");
    type("Senha", "Portal2026");
    fireEvent.click(screen.getByLabelText("Manter conectado neste dispositivo"));
    fireEvent.click(screen.getByRole("button", { name: "Entrar" }));
    await waitFor(() => expect(window.location.pathname).toBe("/inicio"));
    expect(calls[0]).toMatchObject({ method: "POST", url: "/v1/session", body: { email: "carla@ateliecarla.com.br", password: "Portal2026", remember_me: true } });
  });
});

describe("SignUp", () => {
  it("sends step 1, then shows the core's CNPJ error next to the field in step 2", async () => {
    const calls = stubFetch(
      json(201, { id: "sgn_abc", status: "pending_store", owner_name: "Helena Duarte", email: "helena@trigobom.example", store: null, expires_at: null }),
      problem(422, { type: "x", title: "Confira os campos", errors: [{ field: "cnpj", message: "Este CNPJ não é válido. Confira os números." }] }),
    );
    mount(SignUp);
    type("Seu nome", "Helena Duarte");
    type("E-mail", "helena@trigobom.example");
    type("Senha", "TrigoBom2026");
    fireEvent.click(screen.getByRole("button", { name: "Continuar" }));
    await screen.findByRole("heading", { name: "Dados da loja" });
    type("CNPJ", "45987321000111");
    expect((screen.getByLabelText("CNPJ") as HTMLInputElement).value).toBe("45.987.321/0001-11");
    type("Nome da loja", "Padaria Trigo Bom");
    fireEvent.click(screen.getByLabelText("Até R$ 20 mil"));
    fireEvent.click(screen.getByLabelText("Li e aceito os termos de uso e a política de privacidade."));
    fireEvent.click(screen.getByRole("button", { name: "Criar conta" }));
    expect(await screen.findByText("Este CNPJ não é válido. Confira os números.")).toBeTruthy();
    expect(calls[1]).toMatchObject({
      method: "PUT",
      url: "/v1/signups/sgn_abc/store",
      body: { cnpj: "45987321000111", store_name: "Padaria Trigo Bom", monthly_card_volume: "up_to_20k", terms_accepted: true },
    });
  });

  it("asks for the three password rules before sending step 1", async () => {
    const calls = stubFetch();
    mount(SignUp);
    type("Seu nome", "Helena Duarte");
    type("E-mail", "helena@trigobom.example");
    type("Senha", "fraca");
    fireEvent.click(screen.getByRole("button", { name: "Continuar" }));
    expect(await screen.findByText("A senha precisa cumprir os três requisitos acima.")).toBeTruthy();
    expect(screen.getByLabelText("Senha").getAttribute("autocomplete")).toBe("new-password");
    expect(calls).toHaveLength(0);
  });
});

describe("RecoverPassword", () => {
  it("answers the same for any e-mail and shows the check-your-mail step", async () => {
    const calls = stubFetch(empty(202));
    mount(RecoverPassword, "/recuperar-senha");
    type("E-mail", "carla@ateliecarla.com.br");
    fireEvent.click(screen.getByRole("button", { name: "Enviar link" }));
    expect(await screen.findByText("Confira seu e-mail")).toBeTruthy();
    expect(calls[0]).toMatchObject({ url: "/v1/password-resets", body: { email: "carla@ateliecarla.com.br" } });
  });

  it("reads the token from the fragment, drops it from the URL and posts it in the body", async () => {
    const token = "q3T9vV0m1hJ8kR2xYc7LwP4aN6sE5dFgB0zU1iO9tKe";
    const calls = stubFetch(empty(204));
    mount(RecoverPassword, `/recuperar-senha#token=${token}`);
    expect(window.location.hash).toBe("");
    type("Nova senha", "Trigo2027x");
    fireEvent.click(screen.getByRole("button", { name: "Salvar senha nova" }));
    expect(await screen.findByText("Pronto, a senha nova já vale")).toBeTruthy();
    expect(calls[0]).toMatchObject({ url: "/v1/password-resets/confirmation", body: { token, new_password: "Trigo2027x" } });
  });

  it("shows that the link is no longer valid (410)", async () => {
    stubFetch(problem(410, { type: "https://portal-lojista.example/problems/reset-token-invalid", title: "Este link não vale mais" }));
    mount(RecoverPassword, "/recuperar-senha#token=q3T9vV0m1hJ8kR2xYc7LwP4aN6sE5dFgB0zU1iO9tKe");
    type("Nova senha", "Trigo2027x");
    fireEvent.click(screen.getByRole("button", { name: "Salvar senha nova" }));
    expect(await screen.findByText("Este link não vale mais")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Pedir um link novo" })).toBeTruthy();
  });

  it("treats a malformed token as an invalid link without calling the core", () => {
    const calls = stubFetch();
    mount(RecoverPassword, "/recuperar-senha#token=curto");
    expect(screen.getByText("Este link não vale mais")).toBeTruthy();
    expect(calls).toHaveLength(0);
  });
});
