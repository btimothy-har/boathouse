import { expect, test } from "./boathouse";

test("settings are written to the file, and count without a restart", async ({
  page,
  boathouse,
}) => {
  await page.goto(await boathouse.run("link"));
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  const minutes = page.getByLabel("Minutes a check may take");
  await expect(minutes).toHaveValue("60");
  await expect(
    page.getByRole("region", { name: "Engines here" }).getByRole("listitem"),
  ).toHaveCount(1);
  await minutes.fill("90");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  const { port } = new URL(boathouse.url);
  expect(await boathouse.settings()).toEqual({ port: Number(port), check_minutes: 90 });

  await boathouse.writeSettings({ port: Number(port), check_minutes: 45 });
  await page.reload();
  await expect(minutes).toHaveValue("45");
  await boathouse.writeSettings({ port: Number(port), hosts: ["boat.example.net"] });
  await page.reload();
  await expect(page.getByText("Restart Boathouse for the new hosts to count.")).toBeVisible();
});
