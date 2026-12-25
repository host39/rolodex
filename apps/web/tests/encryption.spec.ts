import { readFile } from "node:fs/promises";
import { type Browser, expect, type Page, test } from "@playwright/test";
import {
  ADMINISTRATOR,
  dialog,
  menu,
  openSettings,
  PASSWORD,
  press,
  signIn,
  signUp,
  start,
  takeRecoveryKey,
} from "@tests/rolodex";

const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64"
);
const NEW_PASSWORD = "another long password";

/** A browser that never opened Rolodex. */
const newDevice = async (browser: Browser) => (await browser.newContext()).newPage();

/** Everything that the page sends and receives, apart from the app itself. */
function record(page: Page) {
  const seen: Promise<Buffer | string | null>[] = [];
  page.on("request", (request) => {
    seen.push(Promise.resolve(request.url()), Promise.resolve(request.postDataBuffer()));
  });
  page.on("response", (response) => {
    if (response.url().includes("/api/")) seen.push(response.body().catch(() => null));
  });
  return async () =>
    Buffer.concat((await Promise.all(seen)).map((part) => Buffer.from(part ?? "")));
}

/** Everything that the browser keeps. */
const readStorage = (page: Page) =>
  page.evaluate(async () => {
    const parts = [JSON.stringify(localStorage), JSON.stringify(sessionStorage)];
    const request = indexedDB.open("rolodex");
    const database = await new Promise<IDBDatabase>((resolve) => {
      request.onsuccess = () => resolve(request.result);
    });
    for (const name of database.objectStoreNames) {
      const read = database.transaction(name).objectStore(name).getAll();
      await new Promise((resolve) => {
        read.onsuccess = resolve;
      });
      for (const value of read.result)
        parts.push(
          value.content ? new TextDecoder("latin1").decode(value.content) : JSON.stringify(value)
        );
    }
    database.close();
    return parts;
  });

test("another browser shows contacts, photos and files that nobody else can read", async ({
  page,
  browser,
}) => {
  const read = record(page);
  const { username, recoveryKey } = await signUp(page);
  await page.getByLabel("New Contact").click();
  await page.getByLabel("First Name").fill("Marguerite");
  await page.getByLabel("Email").fill("marguerite@example.org");
  await press(page, "Choose Photo");
  await page.route("**/api/v1/files/*", async (route) => {
    await new Promise((done) => setTimeout(done, 500));
    await route.continue();
  });
  const photo = { name: "harbor.png", mimeType: "image/png", buffer: PIXEL };
  await dialog(page, "Choose Photo").locator("input[type=file]").setInputFiles(photo);
  // The upload is still on its way.
  await press(page, "Use Photo");
  await press(page, "More Fields");
  const letter = { name: "letter.txt", mimeType: "text/plain", buffer: Buffer.from("Dear friend") };
  await page.getByLabel("Attach a File").setInputFiles(letter);
  await expect(page.getByText("letter.txt")).toBeVisible();
  await press(page, "Save Contact");
  await expect(dialog(page, "Marguerite").locator(".intro img")).toBeVisible();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+k");
  await page.keyboard.type("example.org");
  await expect(page.getByText("Contacts · 1")).toBeVisible();

  const other = await newDevice(browser);
  const readOther = record(other);
  await signIn(other, username);
  await expect(other.locator(".avatar img")).toBeVisible();
  await press(other, "Open Marguerite");
  await other.getByRole("button", { name: "Notes and Files" }).click();
  const [download] = await Promise.all([
    other.waitForEvent("download"),
    press(other, "Download letter.txt"),
  ]);
  expect(download.suggestedFilename()).toBe("letter.txt");
  expect(await readFile(await download.path(), "utf8")).toBe("Dear friend");

  const secrets = ["Marguerite", "example.org", "harbor", "letter", "Dear friend", "image/png"];
  const traffic = Buffer.concat([await read(), await readOther()]);
  expect(traffic.includes("RSF1")).toBe(true);
  const kept = [...(await readStorage(page)), ...(await readStorage(other))].join("\n");
  expect(kept).toContain("sealed");
  for (const secret of [...secrets, PASSWORD, recoveryKey]) {
    expect(traffic.includes(secret), `${secret} was sent`).toBe(false);
    expect(kept.includes(secret), `${secret} was stored`).toBe(false);
  }
});

test("a reload locks, and every way to unlock works", async ({ page }) => {
  const client = await page.context().newCDPSession(page);
  await client.send("WebAuthn.enable");
  await client.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      ctap2Version: "ctap2_1",
      transport: "usb",
      hasResidentKey: true,
      hasUserVerification: true,
      hasPrf: true,
      isUserVerified: true,
    },
  });
  const { recoveryKey } = await start(page);
  await openSettings(page, "Account and Encryption");
  await press(page, "Add Passphrase");
  await page.getByLabel("Passphrase", { exact: true }).fill("seven quiet lanterns");
  await press(page, "Add");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await press(page, "Add Security Key");
  await page.getByLabel("Name of the Security Key").fill("Blue Key");
  await press(page, "Add");
  await expect(page.getByText("Blue Key")).toBeVisible();
  await press(page, "Remove Recovery Key");
  await press(page.getByRole("dialog"), "Remove");
  await expect(page.getByRole("alert")).toHaveText(/Add Another One First/);

  const contact = page.getByRole("button", { name: "Open Charlie Lake" });
  await page.reload();
  await page.getByLabel("Password").fill("a wrong password");
  await press(page, "Unlock");
  await expect(page.getByRole("alert")).toBeVisible();
  await page.getByLabel("Password").fill(PASSWORD);
  await press(page, "Unlock");
  await expect(contact).toBeVisible();

  await menu(page, "Lock Rolodex");
  await press(page, "Use Passphrase");
  await page.getByLabel("Passphrase", { exact: true }).fill("seven quiet lanterns");
  await press(page, "Unlock");
  await expect(contact).toBeVisible();

  await menu(page, "Lock Rolodex");
  await press(page, "Use Security Key");
  await page.locator("button[type=submit]").click();
  await expect(contact).toBeVisible();

  await menu(page, "Lock Rolodex");
  await press(page, "Use Recovery Key");
  await page.getByLabel("Recovery Key").fill(recoveryKey);
  await press(page, "Unlock");
  await expect(contact).toBeVisible();
});

test("a new key locks other devices and ends the old recovery key", async ({ page, browser }) => {
  const { username, recoveryKey } = await start(page);
  const other = await newDevice(browser);
  await signIn(other, username);
  await expect(other.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();

  await openSettings(page, "Account and Encryption");
  await press(page, "Replace");
  const replace = dialog(page, "Replace the Key");
  const newRecoveryKey = await takeRecoveryKey(replace);
  await replace.getByLabel("Password").fill(PASSWORD);
  await press(replace, "Replace");
  await expect(replace).toHaveCount(0);

  await other.evaluate(() => window.dispatchEvent(new Event("focus")));
  await press(other, "Use Recovery Key");
  await other.getByLabel("Recovery Key").fill(recoveryKey);
  await press(other, "Unlock");
  await expect(other.getByRole("alert")).toBeVisible();
  await other.getByLabel("Recovery Key").fill(newRecoveryKey);
  await press(other, "Unlock");
  await expect(other.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
});

test("changes reach another device, and signing out deletes the copy", async ({
  page,
  browser,
}) => {
  const { username } = await start(page);
  const other = await newDevice(browser);
  await signIn(other, username);
  await press(other, "Unstar");
  await expect(other.getByRole("button", { name: "Unstar" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Unstar" })).toHaveCount(1);
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.getByRole("button", { name: "Unstar" })).toHaveCount(0);

  await menu(other, "Sign Out");
  await press(dialog(other, "Sign Out of This Device?"), "Sign Out");
  await expect(other.getByRole("button", { name: "Sign In" })).toBeVisible();
  // Only the token of the device and which key the account had.
  expect((await readStorage(other)).slice(2)).toEqual([expect.stringMatching(/^"[\w-]+"$/), "1"]);
  await expect(page.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
});

test("a server that hides the key of an account is not believed", async ({ page }) => {
  const { username } = await start(page);
  await page.route("**/api/auth/vault", (route) =>
    route.fulfill({ status: 404, json: { error: "No vault.", code: "VAULT_MISSING" } })
  );
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.getByText("cannot prove it")).toBeVisible();
  await signIn(page, username);
  await expect(page.getByRole("alert")).toBeVisible();
  await press(page, "I Know Why the Key Is Gone or Older. Continue.");
  await expect(page.getByText("Save Your Recovery Key")).toBeVisible();
});

test("changes without a connection are kept, and the person settles a conflict", async ({
  page,
  browser,
}) => {
  const { username } = await start(page);
  const other = await newDevice(browser);
  await signIn(other, username);
  await expect(other.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
  const change = async (device: Page, email: string) => {
    await press(device, "Open Charlie Lake");
    await press(dialog(device, "Charlie Lake"), "Edit");
    await device.getByLabel("Email").fill(email);
    await press(device, "Save");
    await expect(dialog(device, "Charlie Lake")).toContainText(email);
    await device.keyboard.press("Escape");
  };

  await other.context().setOffline(true);
  await change(other, "stars@example.org");
  await expect(other.getByRole("status")).toHaveText(/1 Change Will Be Sent/);
  expect((await readStorage(other)).join()).not.toContain("stars@example.org");
  await menu(other, "Sign Out");
  await expect(other.getByRole("dialog")).toContainText("1 Change Did Not Reach the Server");
  await press(other.getByRole("dialog"), "Cancel");

  await change(page, "bread@example.org");
  await other.context().setOffline(false);
  await other.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(other.getByText("1 Change on Two Devices at Once")).toBeVisible();
  await press(other, "Review");
  const conflict = other.getByRole("region", { name: "Charlie Lake" });
  await expect(conflict).toContainText("bread@example.org");
  await press(conflict, "Keep Mine");
  await expect(other.getByText("Nothing Was Changed on Two Devices at Once")).toBeVisible();

  // An open contact changes along.
  await press(page, "Open Charlie Lake");
  await expect(dialog(page, "Charlie Lake")).toContainText("bread@example.org");
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(dialog(page, "Charlie Lake")).toContainText("stars@example.org");
});

test("a changed password ends other sessions and still unlocks", async ({ page, browser }) => {
  const { username } = await start(page);
  const other = await newDevice(browser);
  await signIn(other, username);
  await expect(other.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
  await openSettings(page, "Account and Encryption");
  await press(page, "Change Password");
  await page.getByLabel("Current Password").fill(PASSWORD);
  await page.getByLabel("New Password", { exact: true }).fill(NEW_PASSWORD);
  await page.getByLabel("New Password Again").fill(NEW_PASSWORD);
  await press(page, "Change");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await other.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(other.getByText("Your Session Has Ended. Sign In Again.")).toBeVisible();
  await signIn(other, username, NEW_PASSWORD);
  await expect(other.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
});

test("the owner of a server invites somebody and cannot read their contacts", async ({
  page,
  browser,
}) => {
  await signIn(page, ADMINISTRATOR);
  await openSettings(page, "People");
  const username = `guest_${Date.now() % 1e8}`;
  await page.getByLabel("Username").fill(username);
  await press(page, "Invite");
  const link = await page.getByLabel("Link", { exact: true }).inputValue();
  await page.keyboard.press("Escape");
  await expect(page.getByText(username)).toBeVisible();

  const guest = await newDevice(browser);
  await guest.goto(link);
  await guest.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await guest.getByLabel("Password Again").fill(PASSWORD);
  await press(guest, "Save Password");
  await expect(guest.getByText("Your Password Is Saved. Sign In With It.")).toBeVisible();
  expect(guest.url()).not.toContain("enroll");
  await guest.getByLabel("Username").fill(username);
  await guest.getByLabel("Password").fill(PASSWORD);
  await press(guest, "Sign In");
  await takeRecoveryKey(guest);
  await press(guest, "Start");
  await expect(guest.getByLabel("New Contact")).toBeVisible();
  await menu(guest, "Settings");
  await expect(guest.getByRole("button", { name: "People" })).toHaveCount(0);

  await press(page, `Delete ${username}`);
  await press(page.getByRole("dialog"), "Delete");
  await expect(page.getByText(username)).toHaveCount(0);
});
