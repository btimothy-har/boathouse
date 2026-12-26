import { type ChildProcess, execFile, spawn } from "node:child_process";
import { mkdir, mkdtemp, readdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import type { AddressInfo } from "node:net";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import type { Readable, Writable } from "node:stream";
import { promisify } from "node:util";
import { test as base, type Page } from "@playwright/test";
import type { AgentsResponse, Blueprint, BlueprintsResponse } from "../../src/wire";

export { expect, type Page } from "@playwright/test";

/** Asks the server as the open page would, for what the app has no place for. */
export const ask = <T>(page: Page, path: string, body?: object): Promise<T> =>
  page.evaluate(
    async ([path, body]) => {
      const answer = await fetch(`/api/v1/${path}`, {
        ...(body && { method: "POST", body: JSON.stringify(body) }),
        headers: { "Content-Type": "application/json" },
      });
      if (!answer.ok) throw new Error(`${path}: ${await answer.text()}`);
      return answer.json();
    },
    [path, body] as const,
  );

/** Says something to an agent as its terminal would. The app has no such place, and typing needs a terminal. */
export async function tell(page: Page, name: string, text: string): Promise<void> {
  const { agents } = await ask<AgentsResponse>(page, "agents");
  const agent = agents.find(({ person }) =>
    person.kind === "operator" ? person.job.name === name : name === "Foreman",
  );
  if (!agent) throw new Error(`there is no ${name}`);
  await ask(page, `conversations/${agent.conversation_id}/posts`, { text });
}

/** The newest blueprint there is. The app does not show blueprints: they are between an Operator and its Foreman. */
export async function newestBlueprint(page: Page): Promise<Blueprint | undefined> {
  return (await ask<BlueprintsResponse>(page, "blueprints?over=true")).blueprints[0];
}

/** Signs in and adds a worksite, as a person does it. */
export async function addWorksite(page: Page, hopper: Hopper, folder: string): Promise<void> {
  await page.goto(await hopper.run("link"));
  await page.getByRole("button", { name: "Add a worksite" }).click();
  await page.getByLabel(/^Folder/).fill(folder);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await base.expect(page.getByRole("dialog")).toHaveCount(0);
}

/** Writes in `general`, which is what brings a Foreman online. */
export async function write(page: Page, text: string): Promise<void> {
  await page.goto("/#/channels");
  await page.getByRole("link", { name: /general/ }).click();
  await page.getByRole("textbox", { name: "Write in #general" }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await base.expect(page.getByRole("textbox", { name: "Write in #general" })).toHaveValue("");
}

/** Says something on the ticket that is open. */
export async function comment(page: Page, text: string): Promise<void> {
  await page.getByRole("button", { name: "Add a comment" }).click();
  await page.getByRole("textbox", { name: "Add a comment" }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await base.expect(page.getByRole("button", { name: "Add a comment" })).toBeVisible();
}

const BINARY = resolve(
  process.env.HOPPER_BINARY ?? join(import.meta.dirname, "../../../target/debug/hopper"),
);

/** The same program with an engine in it that does what its posts say. */
const WITH_FAKE_ENGINE = join(import.meta.dirname, "../../../target/debug/examples/fake-hopper");

/** The program that keeps terminals, for the tests in which agents really run. Without it they skip themselves. */
export const CORE = process.env.HOPPER_TEST_CORE;

/** Where a core of the test's own keeps everything. The one that the person uses is never touched. */
interface Place {
  folder: string;
  env: NodeJS.ProcessEnv;
}

async function ownPlace(): Promise<Place> {
  // Short, because the path of a socket may have 103 bytes on macOS.
  const folder = await realpath(await mkdtemp(join(tmpdir(), "hw-")));
  const env: NodeJS.ProcessEnv = { PATH: process.env.PATH, SHELL: "/bin/sh", HC_SESSION: "t" };
  const folders = {
    HOME: "h",
    TMPDIR: "t",
    XDG_STATE_HOME: "s",
    XDG_CONFIG_HOME: "c",
    XDG_DATA_HOME: "d",
    XDG_CACHE_HOME: "e",
    XDG_RUNTIME_DIR: "r",
  };
  for (const [name, sub] of Object.entries(folders)) {
    env[name] = join(folder, sub);
    await mkdir(join(folder, sub));
  }
  return { folder, env };
}

const KEEPER = join(import.meta.dirname, "../../../crates/host/rig/keeper.sh");

/** Stops the test's core and server and removes its folders, also when the test is killed. The script says how. */
class Keeper {
  private constructor(
    private readonly tells: Writable,
    private readonly says: AsyncIterator<string>,
  ) {}

  /** Starts the core, if there is a place for one. */
  static async start(core: Place | null, folders: string[]): Promise<Keeper> {
    const program = core ? (CORE ?? "") : "";
    // Node closes a program's input when the program ends, and the script goes on in the background after that.
    const reads = 'exec /bin/sh "$0" "$@" <&3';
    const script = spawn("/bin/sh", ["-c", reads, KEEPER, program, ...folders], {
      env: core?.env ?? { PATH: process.env.PATH },
      cwd: folders[0],
      stdio: ["ignore", "pipe", "inherit", "pipe"],
      // In a process group of its own.
      detached: true,
    });
    const [, says, , tells] = script.stdio;
    const lines = createInterface({ input: says as Readable })[Symbol.asyncIterator]();
    const keeper = new Keeper(tells as Writable, lines);
    await keeper.hears("ready", "the core did not start");
    return keeper;
  }

  private async hears(word: string, otherwise: string): Promise<void> {
    if ((await this.says.next()).value !== word) throw new Error(otherwise);
  }

  /** Has it end this server too. */
  minds(server: number | undefined): void {
    this.tells.write(`server ${server}\n`);
  }

  /** The test has stopped its servers. */
  async finish(): Promise<void> {
    this.tells.end("done\n");
    await this.hears("stopped", "the core did not stop");
  }
}

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const { port } = server.address() as AddressInfo;
  await new Promise((done) => server.close(done));
  return port;
}

/** These processes and all that they started, with everything that those started. */
export async function withDescendants(pids: number[]): Promise<number[]> {
  const { stdout } = await promisify(execFile)("ps", ["-axo", "pid=,ppid="]);
  const lines = stdout.trim().split("\n");
  const parents = lines.map((line) => line.trim().split(/\s+/).map(Number));
  const found = [...pids];
  // It grows while it is walked, down to the last descendant.
  for (const parent of found) {
    for (const [pid, parentPid] of parents) if (pid && parentPid === parent) found.push(pid);
  }
  return found;
}

/** The real program, with a folder of its own that outlives each run of the server. */
export class Hopper {
  private server: ChildProcess | null = null;

  private constructor(
    private readonly home: string,
    readonly url: string,
    private readonly program: string,
    private readonly core: Place | null,
    private readonly keeper: Keeper,
  ) {}

  /** With agents, they run on the fake engine, in the terminals of a core of the test's own if it is to have one. */
  static async make(agents: Agents): Promise<Hopper> {
    const core = agents === "in a core" ? await ownPlace() : null;
    const home = await realpath(await mkdtemp(join(tmpdir(), "hopper-web-")));
    const keeper = await Keeper.start(core, core ? [home, core.folder] : [home]);
    // The page has to find the server again at the same address after a restart.
    const port = await freePort();
    await mkdir(join(home, "config"));
    // The fake engine keeps its conversations here.
    if (agents !== "none") await mkdir(join(home, "talks"));
    // The server starts what keeps terminals from the login shell's `PATH`. Here there is only the system on it.
    if (!core) await writeFile(join(home, ".profile"), "PATH=/usr/bin:/bin\n");
    await writeFile(join(home, "config/settings.json"), JSON.stringify({ port }));
    const program = agents === "none" ? BINARY : WITH_FAKE_ENGINE;
    return new Hopper(home, `http://127.0.0.1:${port}`, program, core, keeper);
  }

  /** A repository with one commit. */
  async repository(): Promise<string> {
    const folder = join(this.home, "repo");
    await mkdir(folder);
    const who = ["-c", "user.name=T", "-c", "user.email=t@example.net"];
    const git = (...args: string[]) => promisify(execFile)("git", args, { cwd: folder });
    await git("init", "-q", "-b", "main");
    await git(...who, "commit", "-q", "--allow-empty", "-m", "first");
    return folder;
  }

  /** Never the terminals of the person who runs the tests. */
  private env(): NodeJS.ProcessEnv {
    if (this.core) return { ...this.core.env, HOPPER_HOME: this.home };
    return {
      ...process.env,
      HOPPER_HOME: this.home,
      HC_SOCKET: join(this.home, "no-core.sock"),
    };
  }

  async start(): Promise<void> {
    const server = spawn(this.program, ["serve"], {
      env: this.env(),
      stdio: ["ignore", "pipe", "inherit"],
    });
    this.server = server;
    this.keeper.minds(server.pid);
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
    return (await promisify(execFile)(this.program, args, { env: this.env() })).stdout.trim();
  }

  /** What a run with a core has of its own: the folders, and the ids of the core, of the server and of all below them. */
  async own(): Promise<{ folders: string[]; pids: number[] }> {
    const { stdout } = await promisify(execFile)(CORE ?? "", ["server", "status", "--json"], {
      env: this.core?.env,
    });
    const pids = await withDescendants([JSON.parse(stdout).pid, this.server?.pid ?? 0]);
    return { folders: [this.home, this.core?.folder ?? ""], pids };
  }

  /** What the file of settings says. */
  async settings(): Promise<unknown> {
    return JSON.parse(await readFile(join(this.home, "config/settings.json"), "utf8"));
  }

  /** As a person does it in an editor. */
  async writeSettings(settings: object): Promise<void> {
    await writeFile(join(this.home, "config/settings.json"), JSON.stringify(settings));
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
    await this.keeper.finish();
  }
}

type Agents = "none" | "without a core" | "in a core";

export const test = base.extend<{
  agents: Agents;
  hopper: Hopper;
  complaints: string[];
}>({
  agents: ["none", { option: true }],
  hopper: async ({ agents }, use) => {
    const hopper = await Hopper.make(agents);
    try {
      await hopper.start();
      await use(hopper);
    } finally {
      await hopper.remove();
    }
  },
  baseURL: ({ hopper }, use) => use(hopper.url),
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
