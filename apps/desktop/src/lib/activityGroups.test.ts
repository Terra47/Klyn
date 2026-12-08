import { describe, expect, it } from "vitest";
import type { ActivityDto } from "../bindings";
import { attentionOf } from "./attention";
import { groupActivity } from "./activityGroups";

const a = (target: string, at: number, op = "delete_path", status = "succeeded") =>
  ({ operation: op, target, status, recordedAtMs: at, failure: null }) as unknown as ActivityDto;

describe("groupActivity", () => {
  it("junta ações iguais e próximas, e separa as diferentes ou distantes", () => {
    const g = groupActivity([
      a("a.tmp", 1_000_000),
      a("b.tmp", 1_010_000),
      a("c.tmp", 1_020_000),
      a("d.tmp", 1_020_000, "delete_path", "failed"),
      a("e.tmp", 5_000_000),
    ]);
    expect(g.map((x) => x.items.length)).toEqual([3, 1, 1]);
  });
});

describe("attentionOf", () => {
  it("marca só os quadrantes a partir de 80%", () => {
    expect(attentionOf({ cpu: 79.9, memory: 80, gpu: null, disk: 95 })).toEqual(["memory", "disk"]);
  });
});
