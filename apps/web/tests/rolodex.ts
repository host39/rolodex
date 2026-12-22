import { expect, type Locator, type Page } from "@playwright/test";

export const PASSWORD = "correct horse battery";
export const ADMINISTRATOR = "owner";

export const press = (area: Page | Locator, name: string) =>
  area.getByRole("button", { name, exact: true }).click();
export const dialog = (page: Page, name: string) => page.getByRole("dialog", { name });
export async function menu(page: Page, name: string) {
  await press(page, "Menu");
  await press(page, name);
}
export async function openSettings(page: Page, section: string) {
  await menu(page, "Settings");
  await press(page, section);
}

/** Saves the recovery key that the page shows, and returns it. */
export async function takeRecoveryKey(area: Page | Locator) {
  const recoveryKey = area.getByTestId("recovery-key");
  await expect(recoveryKey).not.toBeEmpty();
  await area.getByRole("switch", { name: "I Saved My Recovery Key" }).click();
  return (await recoveryKey.textContent()) ?? "";
}

let accounts = 0;

/** Creates an account and its key. */
export async function signUp(page: Page) {
  const username = `user_${process.pid}_${Date.now() % 1e8}_${++accounts}`;
  await page.goto("/");
  await press(page, "Create an Account");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByLabel("Password Again").fill(PASSWORD);
  await press(page, "Create Account");
  const recoveryKey = await takeRecoveryKey(page);
  await press(page, "Start");
  await expect(page.getByLabel("New Contact")).toBeVisible();
  return { username, recoveryKey };
}

export async function signIn(page: Page, username: string, password = PASSWORD) {
  await page.goto("/");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(password);
  await press(page, "Sign In");
}

const PEOPLE = [
  {
    name: "Charlie Lake",
    tags: ["School"],
    starred: true,
    work: "Teacher",
    employer: "Example School",
    numbers: ["5551111111"],
    custom: { Email: "charlie@example.org" },
  },
  { name: "Dana Reed", tags: ["Work"], met: "Festival" },
  { name: "Dana R", numbers: ["5552222222"] },
];

/** An account with three contacts. */
export async function start(page: Page) {
  const account = await signUp(page);
  await importFile(page, "Rolodex File", JSON.stringify({ contacts: PEOPLE }));
  await expect(page.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
  return account;
}

export async function importFile(page: Page, source: string, text: string) {
  await menu(page, "Import and Export");
  await page.getByRole("radio", { name: new RegExp(source) }).check();
  const file = { name: "contacts", mimeType: "text/plain", buffer: Buffer.from(text) };
  await page.locator("input[type=file]").setInputFiles(file);
  await expect(page.getByRole("heading", { name: / in This / })).toBeVisible();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Import", exact: true })
    .last()
    .click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
}
