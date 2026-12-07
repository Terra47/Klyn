import { describe, expect, it } from "vitest";
import { buildReport } from "./report";

const t = (k: string) => k;

describe("buildReport", () => {
  it("lists only provided sections and never invents values", () => {
    const text = buildReport(
      { hardware: null, disks: null, battery: null, events: [] },
      t,
      new Date("2026-12-07T00:00:00Z"),
    );
    expect(text).toContain("2026-12-07T00:00:00.000Z");
    expect(text).toContain("battery.none");
    expect(text).toContain("events.none");
    expect(text).not.toContain("hardware.title");
    expect(text).not.toContain("diskHealth.title");
  });

  it("shows missing numbers as a dash, not zero", () => {
    const text = buildReport(
      {
        hardware: null,
        disks: [
          {
            name: "Disk",
            mediaType: null,
            busType: null,
            sizeBytes: null,
            health: "Healthy",
            temperatureC: null,
            wearPercent: null,
            powerOnHours: null,
            readErrors: null,
            verdict: "unknown",
            reasons: [],
            smart: [],
            writeErrors: null,
            notes: [],
          },
        ],
        battery: undefined,
        events: null,
      },
      t,
      new Date(0),
    );
    expect(text).toContain("diskHealth.wear: —");
  });
});
