import { describe, expect, it } from "vitest";
import { buildBackup, parseBackup } from "./settingsBackup";

const base = {
  theme: "dark" as const,
  language: "pt-BR" as const,
  quarantineRetention: "30d",
  cleanupDestination: "recycle",
};

describe("settings backup", () => {
  it("round-trips", () => {
    const b = buildBackup(base);
    expect(parseBackup(JSON.stringify(b))).toEqual(b);
  });

  it("never stores permanent deletion", () => {
    const b = buildBackup({ ...base, cleanupDestination: "permanent" });
    expect(b.cleanupDestination).toBe("quarantine");
  });

  it("rejects permanent deletion, unknown values, other apps and huge files", () => {
    const good = buildBackup(base);
    expect(parseBackup(JSON.stringify({ ...good, cleanupDestination: "permanent" }))).toBeNull();
    expect(parseBackup(JSON.stringify({ ...good, theme: "neon" }))).toBeNull();
    expect(parseBackup(JSON.stringify({ ...good, app: "other" }))).toBeNull();
    expect(parseBackup("not json")).toBeNull();
    expect(parseBackup(" ".repeat(5000))).toBeNull();
  });
});
