import { describe, expect, it } from "vitest";
import { safeReturnPath } from "./StatusPages";

describe("safeReturnPath", () => {
  it("keeps paths inside the app", () => {
    expect(safeReturnPath("/vendas")).toBe("/vendas");
  });

  it("refuses anything that could leave the app", () => {
    for (const bad of ["//evil.example", "/\\evil.example", "https://evil.example", "javascript:alert(1)", "", undefined, 42]) {
      expect(safeReturnPath(bad)).toBe("/inicio");
    }
  });
});
