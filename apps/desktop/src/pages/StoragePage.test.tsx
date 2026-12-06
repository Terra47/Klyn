import { describe, expect, it } from "vitest";
import { largestFiles } from "./StoragePage";

const file = (name: string, size: number) => ({
  name,
  isDir: false,
  sizeBytes: size,
  files: 1,
  children: [],
  othersBytes: 0,
  partial: false,
});

describe("largestFiles", () => {
  it("coleta arquivos de subpastas com o caminho percorrido", () => {
    const tree = {
      name: "C:\\",
      isDir: true,
      sizeBytes: 15,
      files: 2,
      othersBytes: 0,
      partial: false,
      children: [
        file("a.bin", 10),
        {
          name: "d",
          isDir: true,
          sizeBytes: 5,
          files: 1,
          othersBytes: 0,
          partial: false,
          children: [file("b.bin", 5)],
        },
      ],
    };
    const out = largestFiles(tree);
    expect(out.map((e) => e.path.join("/"))).toEqual(["a.bin", "d/b.bin"]);
  });
});
