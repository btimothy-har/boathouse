import { expect, test } from "vitest";
import { isPicture, LARGEST, MOST, sizeWords, whyNot } from "../src/files";
import { attachmentTypes } from "./wire/examples";

test("a file that the server would refuse is refused before it is sent", () => {
  const file = (size: number) => ({ name: "a.txt", size });
  expect(whyNot(file(1), 0)).toBeNull();
  expect(whyNot(file(LARGEST), MOST - 1)).toBeNull();
  expect(whyNot(file(0), 0)).toBe("a.txt is empty, or a folder.");
  expect(whyNot(file(LARGEST + 1), 0)).toBe("a.txt is larger than 10.0 MB.");
  expect(whyNot(file(1), MOST)).toBe("A message takes at most 10 files.");
});

test("sizes are short", () => {
  expect([1, 1023, 1024, 34_512, 1024 * 1024 - 1, LARGEST].map(sizeWords)).toEqual([
    "1 B",
    "1023 B",
    "1 KB",
    "34 KB",
    "1.0 MB",
    "10.0 MB",
  ]);
});

test("only the pictures that a browser draws are shown", () => {
  const all = Object.keys(attachmentTypes) as (keyof typeof attachmentTypes)[];
  expect(all.filter((type) => isPicture({ type })).sort()).toEqual([
    "image/gif",
    "image/jpeg",
    "image/png",
    "image/webp",
  ]);
});
