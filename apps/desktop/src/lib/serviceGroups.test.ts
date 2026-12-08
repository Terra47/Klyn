import { describe, expect, it } from "vitest";
import { groupSessionServices, sessionBase } from "./serviceGroups";

const svc = (name: string) => ({ name });

describe("sessionBase", () => {
  it("recognizes per-session instances", () => {
    expect(sessionBase("AarSvc_12b92a")).toBe("AarSvc");
    expect(sessionBase("UserDataSvc_12B92A")).toBe("UserDataSvc");
  });
  it("leaves ordinary names alone", () => {
    expect(sessionBase("Spooler")).toBeNull();
    expect(sessionBase("Some_Service")).toBeNull();
    expect(sessionBase("Svc_12")).toBeNull();
  });
});

describe("groupSessionServices", () => {
  it("groups two or more instances of the same service in the first position", () => {
    const rows = groupSessionServices([
      svc("A"),
      svc("UserDataSvc_12b92a"),
      svc("B"),
      svc("UserDataSvc_99aa11"),
    ]);
    expect(
      rows.map((r) => (r.kind === "group" ? `g:${r.base}:${r.members.length}` : r.service.name)),
    ).toEqual(["A", "g:UserDataSvc:2", "B"]);
  });
  it("keeps a lone instance as a normal row", () => {
    const rows = groupSessionServices([svc("AarSvc_12b92a")]);
    expect(rows).toEqual([{ kind: "service", service: svc("AarSvc_12b92a") }]);
  });
});
