import { describe, expect, it } from "vitest";
import { appTag } from "./appTags";

describe("appTag", () => {
  it("flags Xbox components, drivers and runtimes by name", () => {
    expect(appTag({ name: "Xbox Game Bar Plugin" })).toBe("xbox");
    expect(appTag({ name: "XBOX" })).toBe("xbox");
    expect(appTag({ name: "AMD Chipset Software" })).toBe("driver");
    expect(appTag({ name: "Microsoft Visual C++ 2015-2022 Redistributable (x64)" })).toBe("system");
    expect(appTag({ name: "Microsoft .NET Runtime - 8.0.1" })).toBe("system");
  });
  it("leaves ordinary programs unflagged", () => {
    expect(appTag({ name: "Firefox" })).toBeNull();
    expect(appTag({ name: "Boxer" })).toBeNull();
  });
});
