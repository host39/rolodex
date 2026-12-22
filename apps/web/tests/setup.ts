import { expect, test } from "@playwright/test";
import { ADMINISTRATOR, PASSWORD, press, takeRecoveryKey } from "@tests/rolodex";

test("the first account needs the setup token", async ({ page }, { config }) => {
  await page.goto("/");
  await page.getByLabel("Username").fill(ADMINISTRATOR);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByLabel("Password Again").fill(PASSWORD);
  await page.getByLabel("Setup Token").fill("wrong-token-wrong-token");
  await press(page, "Create Account");
  await expect(page.getByRole("alert")).toBeVisible();
  await page.getByLabel("Setup Token").fill(config.metadata.setupToken);
  await press(page, "Create Account");
  await expect(page.getByRole("button", { name: "Start" })).toBeDisabled();
  await takeRecoveryKey(page);
  await press(page, "Start");
  await expect(page.getByLabel("New Contact")).toBeVisible();
});
