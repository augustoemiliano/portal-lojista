import { cleanup, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it } from "vitest";
import { Field } from "./Field";

afterEach(cleanup);

describe("Field", () => {
  it("labels the input and is valid when there is no error", () => {
    render(() => <Field label="E-mail" type="email" />);
    const input = screen.getByLabelText("E-mail");
    expect(input.tagName).toBe("INPUT");
    expect(input.getAttribute("aria-invalid")).toBeNull();
    expect(input.getAttribute("aria-describedby")).toBeNull();
  });

  it("marks the input invalid and links the error message", () => {
    render(() => <Field label="E-mail" error="Digite um e-mail completo." />);
    const input = screen.getByLabelText("E-mail");
    const error = screen.getByText("Digite um e-mail completo.");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(input.getAttribute("aria-describedby")).toBe(error.id);
  });

  it("describes the input with hint and error together, and clears the error reactively", () => {
    const [error, setError] = createSignal<string | undefined>("Obrigatório.");
    render(() => <Field label="Senha" hint="8 caracteres ou mais." error={error()} />);
    const input = screen.getByLabelText("Senha");
    const hint = screen.getByText("8 caracteres ou mais.");
    expect(input.getAttribute("aria-describedby")).toBe(`${hint.id} ${screen.getByText("Obrigatório.").id}`);

    setError(undefined);

    expect(screen.queryByText("Obrigatório.")).toBeNull();
    expect(input.getAttribute("aria-invalid")).toBeNull();
    expect(input.getAttribute("aria-describedby")).toBe(hint.id);
  });

  it("gives each field its own id", () => {
    render(() => (
      <>
        <Field label="Um" />
        <Field label="Dois" />
      </>
    ));
    expect(screen.getByLabelText("Um").id).not.toBe(screen.getByLabelText("Dois").id);
  });
});
