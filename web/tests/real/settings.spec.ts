import { expect, test } from "./hopper";

test("settings are written to the file, and count without a restart", async ({ page, hopper }) => {
  await page.goto(await hopper.run("link"));
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  const minutes = page.getByLabel("Minutes a check may take");
  await expect(minutes).toHaveValue("60");
  await expect(
    page.getByRole("region", { name: "Engines here" }).getByRole("listitem"),
  ).toHaveCount(1);
  await minutes.fill("90");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  const { port } = new URL(hopper.url);
  expect(await hopper.settings()).toEqual({ port: Number(port), check_minutes: 90 });

  await hopper.writeSettings({ port: Number(port), check_minutes: 45 });
  await page.reload();
  await expect(minutes).toHaveValue("45");
  await hopper.writeSettings({ port: Number(port), hosts: ["job.example.net"] });
  await page.reload();
  await expect(page.getByText("Restart Hopper for the new hosts to count.")).toBeVisible();
});
