import { describe, expect, it } from "vitest";
import { destinationPath } from "./MoveFilesDialog";

describe("destinationPath", () => {
  it("joins the disk and the folder with one backslash", () => {
    expect(destinationPath("D:\\", "Frios")).toBe("D:\\Frios");
    expect(destinationPath("D:", "\\Frios\\")).toBe("D:\\Frios");
  });
  it("uses the disk root when the folder is empty", () => {
    expect(destinationPath("E:\\", "  ".trim())).toBe("E:\\");
  });
});
