import { describe, expect, it } from "vitest";
import { isLinux } from "./platform";

describe("isLinux", () => {
  it("reconhece o WebKitGTK no Linux", () => {
    expect(
      isLinux("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)"),
    ).toBe(true);
  });
  it("não confunde Windows nem Android", () => {
    expect(isLinux("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/120")).toBe(
      false,
    );
    expect(isLinux("Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36")).toBe(false);
  });
});
