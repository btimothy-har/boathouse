import { type ChildProcess, execFile, spawn } from "node:child_process";
import { mkdir, mkdtemp, readdir, rename, rm, writeFile } from "node:fs/promises";
import type { AddressInfo } from "node:net";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";
import { test as base } from "@playwright/test";

export { expect, type Page } from "@playwright/test";

const BINARY = resolve(
  process.env.BOATHOUSE_BINARY ?? join(import.meta.dirname, "../../../target/debug/boathouse"),
);

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const { port } = server.address() as AddressInfo;
  await new Promise((done) => server.close(done));
  return port;
}

/** The real program, with a folder of its own that outlives each run of the server. */
export class Boathouse {
  private server: ChildProcess | null = null;

  private constructor(
    private readonly home: string,
    readonly url: string,
  ) {}

  static async make(): Promise<Boathouse> {
    const home = await mkdtemp(join(tmpdir(), "boathouse-web-"));
    // The page has to find the server again at the same address after a restart.
    const port = await freePort();
    await mkdir(join(home, "config"));
    await writeFile(join(home, "config/settings.json"), JSON.stringify({ port }));
    return new Boathouse(home, `http://127.0.0.1:${port}`);
  }

  /** Never the terminals of the person who runs the tests. */
  private env(): NodeJS.ProcessEnv {
    return {
      ...process.env,
      BOATHOUSE_HOME: this.home,
      HC_SOCKET: join(this.home, "no-core.sock"),
    };
  }

  async start(): Promise<void> {
    const server = spawn(BINARY, ["serve"], {
      env: this.env(),
      stdio: ["ignore", "pipe", "inherit"],
    });
    this.server = server;
    await new Promise<void>((done, fail) => {
      server.once("error", fail);
      server.once("exit", () => fail(new Error("the server ended before it listened")));
      createInterface({ input: server.stdout }).on("line", (line) => {
        if (line.includes("listening on http://")) done();
      });
    });
  }

  /** `SIGKILL` ends it as a crash would. */
  async stop(signal: "SIGTERM" | "SIGKILL" = "SIGTERM"): Promise<void> {
    const server = this.server;
    this.server = null;
    if (!server || server.exitCode !== null) return;
    const ended = new Promise((done) => server.once("exit", done));
    server.kill(signal);
    await ended;
  }

  /** What a command of the program prints. */
  async run(...args: string[]): Promise<string> {
    return (await promisify(execFile)(BINARY, args, { env: this.env() })).stdout.trim();
  }

  /** Dates every backup a day back, as if a day had passed. The next start then makes a new one. */
  async letADayPass(): Promise<void> {
    const folder = join(this.home, "state/backups");
    // Oldest first, so that none takes the name of another.
    for (const file of (await readdir(folder)).sort()) {
      const before = new Date(Date.parse(file.replace(".db", "")) - 86_400_000);
      await rename(join(folder, file), join(folder, `${before.toISOString().slice(0, 10)}.db`));
    }
  }

  async remove(): Promise<void> {
    await this.stop("SIGKILL");
    await rm(this.home, { recursive: true, force: true });
  }
}

export const test = base.extend<{ boathouse: Boathouse; complaints: string[] }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names of what a fixture needs from here
  boathouse: async ({}, use) => {
    const boathouse = await Boathouse.make();
    try {
      await boathouse.start();
      await use(boathouse);
    } finally {
      await boathouse.remove();
    }
  },
  baseURL: ({ boathouse }, use) => use(boathouse.url),
  /** What the browser refused because of the server's content security policy, and errors nobody caught. */
  complaints: [
    async ({ context }, use) => {
      const complaints: string[] = [];
      context.on("console", (message) => {
        if (/content security policy/i.test(message.text())) complaints.push(message.text());
      });
      context.on("weberror", (error) => complaints.push(String(error.error())));
      await use(complaints);
      base.expect(complaints).toEqual([]);
    },
    { auto: true },
  ],
});
