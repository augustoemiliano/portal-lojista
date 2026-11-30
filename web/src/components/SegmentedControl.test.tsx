import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it } from "vitest";
import { nextIndex, SegmentedControl } from "./SegmentedControl";

afterEach(cleanup);

type Period = "7" | "30" | "90" | "365";

function Harness(props: { disabled?: Period[] }) {
  const [value, setValue] = createSignal<Period>("7");
  return (
    <SegmentedControl<Period>
      label="Período"
      value={value()}
      onChange={setValue}
      options={(["7", "30", "90", "365"] as const).map((v) => ({
        value: v,
        label: `${v} dias`,
        disabled: props.disabled?.includes(v) ?? false,
      }))}
    />
  );
}

const radio = (name: string) => screen.getByRole("radio", { name }) as HTMLInputElement;

describe("nextIndex", () => {
  it("moves with arrows and wraps around", () => {
    const none = [false, false, false];
    expect(nextIndex("ArrowRight", 0, none)).toBe(1);
    expect(nextIndex("ArrowDown", 2, none)).toBe(0);
    expect(nextIndex("ArrowLeft", 0, none)).toBe(2);
    expect(nextIndex("ArrowUp", 1, none)).toBe(0);
  });

  it("skips disabled options and handles Home and End", () => {
    const disabled = [true, false, true, false];
    expect(nextIndex("ArrowRight", 1, disabled)).toBe(3);
    expect(nextIndex("ArrowRight", 3, disabled)).toBe(1);
    expect(nextIndex("Home", 3, disabled)).toBe(1);
    expect(nextIndex("End", 1, disabled)).toBe(3);
  });

  it("ignores other keys and all-disabled groups", () => {
    expect(nextIndex("Enter", 0, [false, false])).toBe(-1);
    expect(nextIndex("ArrowRight", 0, [true, true])).toBe(-1);
  });
});

describe("SegmentedControl", () => {
  it("is a named radio group with only the checked radio selected", () => {
    render(() => <Harness />);
    expect(screen.getByRole("radiogroup", { name: "Período" })).toBeTruthy();
    expect(radio("7 dias").checked).toBe(true);
    expect(radio("30 dias").checked).toBe(false);
  });

  it("selects and focuses the next option with the arrow keys", () => {
    render(() => <Harness />);
    radio("7 dias").focus();

    fireEvent.keyDown(radio("7 dias"), { key: "ArrowRight" });
    expect(radio("30 dias").checked).toBe(true);
    expect(document.activeElement).toBe(radio("30 dias"));

    fireEvent.keyDown(radio("30 dias"), { key: "ArrowLeft" });
    fireEvent.keyDown(radio("7 dias"), { key: "ArrowLeft" });
    expect(radio("365 dias").checked).toBe(true);
    expect(document.activeElement).toBe(radio("365 dias"));
  });

  it("jumps with Home and End and skips disabled options", () => {
    render(() => <Harness disabled={["30"]} />);
    radio("7 dias").focus();

    fireEvent.keyDown(radio("7 dias"), { key: "ArrowRight" });
    expect(radio("90 dias").checked).toBe(true);

    fireEvent.keyDown(radio("90 dias"), { key: "End" });
    expect(radio("365 dias").checked).toBe(true);

    fireEvent.keyDown(radio("365 dias"), { key: "Home" });
    expect(radio("7 dias").checked).toBe(true);
    expect(document.activeElement).toBe(radio("7 dias"));
  });

  it("selects on click", () => {
    render(() => <Harness />);
    fireEvent.click(radio("90 dias"));
    expect(radio("90 dias").checked).toBe(true);
  });
});
