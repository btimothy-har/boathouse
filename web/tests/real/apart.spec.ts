import { mkdir, mkdtemp, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test as base, expect } from "@playwright/test";
import { Apart, check, checkPort } from "./apart";

/** A folder with what is the test's in `own`, and what is the person's in `theirs`. */
const test = base.extend<{ folder: string }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names from it.
  folder: async ({}, use) => {
    const folder = await realpath(await mkdtemp(join(tmpdir(), "hopper-apart-")));
    await mkdir(join(folder, "own/config"), { recursive: true });
    await mkdir(join(folder, "theirs"));
    await symlink(join(folder, "theirs"), join(folder, "own/link"));
    await use(folder);
    await rm(folder, { recursive: true, force: true });
  },
});

test("a program inherits nothing, and all its places are the test's", async ({ folder }) => {
  const apart = await Apart.make(join(folder, "own"), "/usr/bin:/bin");
  try {
    const lines = (await apart.run("/usr/bin/env", [])).split("\n");
    // macOS adds this one to every program.
    const names = lines
      .map((line) => line.split("=")[0])
      .filter((name) => name !== "__CF_USER_TEXT_ENCODING");
    expect(names.sort()).toEqual(Object.keys(apart.env).sort());
    await check(apart.env, [join(folder, "own"), apart.folder]);
  } finally {
    await rm(apart.folder, { recursive: true, force: true });
  }
});

test("an environment that leads to the person is refused", async ({ folder }) => {
  const own = join(folder, "own");
  const good = {
    HOPPER_HOME: own,
    HOME: own,
    XDG_STATE_HOME: own,
    XDG_RUNTIME_DIR: own,
    SHELL: "/bin/sh",
    HC_SESSION: "t",
  };
  await check(good, [own]);
  const places = ["HOPPER_HOME", "HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"];
  const ways: [string, string | undefined][] = [
    ...places.flatMap((name) =>
      [undefined, join(folder, "theirs"), join(own, "link"), `${own}/../theirs`, "own"].map(
        (value): [string, string | undefined] => [name, value],
      ),
    ),
    ["SHELL", undefined],
    ["HC_SESSION", undefined],
    ["HC_SESSION", "default"],
    ["HC_SOCKET", join(own, "core.sock")],
    ["HC_TERMINAL_ID", "one"],
  ];
  for (const [name, value] of ways) {
    const refused = check({ ...good, [name]: value }, [own]);
    await expect(refused, `${name}=${value}`).rejects.toThrow(`the person's: ${name} is`);
  }
});

test("a server that would take the usual port is refused", async ({ folder }) => {
  const own = join(folder, "own");
  const refused = "could take port 7430";
  await expect(checkPort(own)).rejects.toThrow(refused);
  for (const settings of [{}, { hosts: [] }, { port: 7430 }]) {
    await writeFile(join(own, "config/settings.json"), JSON.stringify(settings));
    await expect(checkPort(own)).rejects.toThrow(refused);
  }
  await writeFile(join(own, "config/settings.json"), JSON.stringify({ port: 7000 }));
  await checkPort(own);
});
