import { type ChildProcess, execFile, type SpawnOptions, spawn } from "node:child_process";
import { mkdir, mkdtemp, readFile, realpath } from "node:fs/promises";
import { tmpdir } from "node:os";
import { isAbsolute, join, sep } from "node:path";
import { promisify } from "node:util";

/** What the server listens on when nobody says a port, and so what the person's own one does. */
const USUAL_PORT = 7430;

const HOW = "Take the environment from `Apart` in web/tests/real/apart.ts";

/** Whether this folder is one of the others or in one, wherever links lead. One that is not there is in none. */
async function isInside(path: string, folders: string[]): Promise<boolean> {
  const real = isAbsolute(path) ? await realpath(path).catch(() => null) : null;
  return folders.some((own) => real === own || real?.startsWith(own + sep));
}

/** Throws when programs with these variables could reach what is the person's. The folders are real paths. */
export async function check(env: NodeJS.ProcessEnv, folders: string[]): Promise<void> {
  const refuse = (what: string) => {
    throw new Error(`this test could reach what is the person's: ${what}. ${HOW}`);
  };
  for (const name of ["HOPPER_HOME", "HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"]) {
    if (!(await isInside(env[name] ?? "", folders)))
      refuse(`${name} is missing or outside of the test's folders`);
  }
  for (const name of ["SHELL", "HC_SESSION"]) if (!env[name]) refuse(`${name} is missing`);
  if (env.HC_SESSION === "default") refuse("HC_SESSION is not a name of the test's own");
  const others = Object.keys(env).filter((name) => /^HC_(?!SESSION$)/.test(name));
  if (others[0]) refuse(`${others[0]} is about a core or a terminal that is not the test's`);
}

/** Throws when a server with this home would listen where the person's own one does. */
export async function checkPort(home: string): Promise<void> {
  const text = await readFile(join(home, "config/settings.json"), "utf8").catch(() => "{}");
  const { port } = JSON.parse(text);
  if (typeof port === "number" && port !== USUAL_PORT) return;
  throw new Error(
    `this test's server could take port ${USUAL_PORT}, which is the person's: ` +
      `write another "port" into its settings first`,
  );
}

/**
 * The environment of a test's programs, and the one way to start them. They inherit nothing, since Hopper and the core
 * follow what they inherit and fall back to what the person has. `make layout` sees to it that no test starts one in
 * another way.
 */
export class Apart {
  private constructor(
    /** Where the programs work, and all that is not Hopper's own. */
    readonly folder: string,
    private readonly folders: string[],
    readonly env: Readonly<NodeJS.ProcessEnv>,
  ) {}

  /** `home` is where Hopper keeps its files. */
  static async make(home: string, path: string | undefined): Promise<Apart> {
    // Short, because the path of a socket may have 103 bytes on macOS.
    const folder = await realpath(await mkdtemp(join(tmpdir(), "hw-")));
    const env: NodeJS.ProcessEnv = {
      PATH: path,
      SHELL: "/bin/sh",
      HC_SESSION: "t",
      HOPPER_HOME: home,
    };
    const places = {
      HOME: "h",
      TMPDIR: "t",
      XDG_STATE_HOME: "s",
      XDG_CONFIG_HOME: "c",
      XDG_DATA_HOME: "d",
      XDG_CACHE_HOME: "e",
      XDG_RUNTIME_DIR: "r",
    };
    for (const [name, sub] of Object.entries(places)) {
      env[name] = join(folder, sub);
      await mkdir(join(folder, sub));
    }
    return new Apart(folder, [folder, home], env);
  }

  async start(program: string, args: string[], options: SpawnOptions): Promise<ChildProcess> {
    await check(this.env, this.folders);
    return spawn(program, args, { ...options, cwd: this.folder, env: this.env });
  }

  /** What the program prints. */
  async run(program: string, args: string[]): Promise<string> {
    await check(this.env, this.folders);
    const options = { cwd: this.folder, env: this.env };
    return (await promisify(execFile)(program, args, options)).stdout.trim();
  }
}
