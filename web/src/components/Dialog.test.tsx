import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Button } from "./Button";
import { Dialog } from "./Dialog";

afterEach(cleanup);

function Harness(props: { onClose?: () => void }) {
  const [open, setOpen] = createSignal(false);
  const close = () => {
    props.onClose?.();
    setOpen(false);
  };
  return (
    <>
      <Button onClick={() => setOpen(true)}>Abrir</Button>
      <Dialog
        open={open()}
        onClose={close}
        title="Confirmar antecipação?"
        actions={
          <>
            <Button variant="outline" autofocus onClick={close}>
              Cancelar
            </Button>
            <Button onClick={close}>Confirmar</Button>
          </>
        }
      />
    </>
  );
}

const dialog = () => document.querySelector("dialog") as HTMLDialogElement;

describe("Dialog", () => {
  it("opens as a modal named by its title and moves focus to the autofocus action", () => {
    render(() => <Harness />);
    const opener = screen.getByRole("button", { name: "Abrir" });
    opener.focus();
    fireEvent.click(opener);

    expect(dialog().open).toBe(true);
    expect(dialog().getAttribute("aria-labelledby")).toBe(dialog().querySelector("h2")?.id);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Cancelar" }));
  });

  it("falls back to the first focusable element when nothing has autofocus", () => {
    const [open, setOpen] = createSignal(false);
    render(() => (
      <Dialog open={open()} onClose={() => setOpen(false)} title="Sem autofocus" actions={<Button>Ok</Button>} />
    ));
    setOpen(true);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Ok" }));
  });

  it("closes on Esc, reports it through onClose and returns focus to the opener", () => {
    const onClose = vi.fn();
    render(() => <Harness onClose={onClose} />);
    const opener = screen.getByRole("button", { name: "Abrir" });
    opener.focus();
    fireEvent.click(opener);
    expect(dialog().open).toBe(true);

    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(dialog().open).toBe(false);
    expect(document.activeElement).toBe(opener);
  });

  it("returns focus to the opener when closed by an action", () => {
    render(() => <Harness />);
    const opener = screen.getByRole("button", { name: "Abrir" });
    opener.focus();
    fireEvent.click(opener);

    fireEvent.click(screen.getByRole("button", { name: "Confirmar" }));

    expect(dialog().open).toBe(false);
    expect(document.activeElement).toBe(opener);
  });
});
