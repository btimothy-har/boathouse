import { type BrowserContext, test as base } from "@playwright/test";
import { StandIn } from "./stand-in";

export { expect, type Page } from "@playwright/test";

const signIn = (context: BrowserContext, server: StandIn) =>
  context.addCookies([{ name: "boathouse_session", value: server.newSession(), url: server.url }]);

/** Each test gets a server of its own, and a browser that is signed in to it unless the test says otherwise. */
export const test = base.extend<{ server: StandIn; signedIn: boolean }>({
  signedIn: [true, { option: true }],
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names of what a fixture needs from here
  server: async ({}, use) => {
    const server = new StandIn();
    await server.start();
    await use(server);
    await server.stop();
  },
  baseURL: ({ server }, use) => use(server.url),
  context: async ({ context, server, signedIn }, use) => {
    if (signedIn) await signIn(context, server);
    await use(context);
  },
});
