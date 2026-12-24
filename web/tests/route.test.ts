import { expect, test } from "vitest";
import { hrefTo, parseRoute, type Route } from "../src/route";

test.each<Exclude<Route, { view: "unknown" }>>([
  { view: "waiting" },
  { view: "channels", conversation: null },
  { view: "channels", conversation: 12 },
  { view: "board" },
  { view: "agents" },
])("an address leads back to its view: %o", (route) => {
  expect(parseRoute(hrefTo(route))).toEqual(route);
});

test("the bare address opens the board", () => {
  expect(parseRoute("")).toEqual({ view: "board" });
  expect(parseRoute("#/")).toEqual({ view: "board" });
});

test.each(["#/nowhere", "#/board/1", "#/channels/0", "#/channels/1e3", "#/channels/1/2"])(
  "%s is no address",
  (hash) => {
    expect(parseRoute(hash)).toEqual({ view: "unknown" });
  },
);
