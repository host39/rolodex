import {
  back,
  connect,
  disconnect,
  enterPin,
  install,
  open,
  readPhonebook,
  refusePin,
  saveDownload,
  shell,
  shot,
  stop,
  tap,
  whoCalls,
} from "@android/phone";
import { expect, type Page, test } from "@playwright/test";
import { dialog, menu, PASSWORD, press, start } from "@tests/rolodex";

const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64"
);
const LETTER = "/sdcard/Download/letter.txt";
const contact = (page: Page, name = "Charlie Lake") =>
  page.getByRole("button", { name: `Open ${name}` });
const look = (page: Page) => page.evaluate(() => window.dispatchEvent(new Event("focus")));

test("the app signs in, works offline, opens with the screen lock and forgets", async ({
  page: browser,
  baseURL,
}) => {
  const { port } = new URL(baseURL ?? "");
  const { username } = await start(browser);
  await press(browser, "Open Charlie Lake");
  await press(dialog(browser, "Charlie Lake"), "Edit");
  const letter = { name: "letter.txt", mimeType: "text/plain", buffer: Buffer.from("Dear friend") };
  await browser.getByLabel("Attach a File").setInputFiles(letter);
  await press(browser, "Choose Photo");
  const photo = { name: "harbor.png", mimeType: "image/png", buffer: PIXEL };
  await dialog(browser, "Choose Photo").locator("input[type=file]").setInputFiles(photo);
  await press(browser, "Use Photo");
  await press(browser, "Save");
  await expect(dialog(browser, "Charlie Lake").getByRole("button", { name: "Edit" })).toBeVisible();
  await browser.keyboard.press("Escape");

  const uninstall = install();
  try {
    connect(port);
    let app = await open();
    await expect(app.getByRole("heading", { name: "Connect to Your Server" })).toBeVisible();
    shot("server");
    await app.getByLabel("Address").fill(baseURL ?? "");
    await press(app, "Continue");
    await app.getByLabel("Username").fill(username);
    await app.getByLabel("Password").fill(PASSWORD);
    shot("sign-in");
    await press(app, "Sign In");
    await enterPin();
    await expect(contact(app)).toBeVisible();
    shot("contacts");

    // Photos and files come when they are opened.
    await contact(app).click();
    await app.getByRole("button", { name: "Notes and Files" }).click();
    await press(app, "Download letter.txt");
    await saveDownload();
    await expect.poll(() => shell("cat", LETTER, "||", "true")).toBe("Dear friend");
    shot("contact");
    back();
    await expect(dialog(app, "Charlie Lake")).toHaveCount(0);

    // Only who was chosen, and only what a call needs, goes to the phone's own contacts.
    expect(whoCalls("5551111111")).not.toContain("Charlie");
    await contact(app).click();
    await app.getByRole("switch", { name: "Phone Sync" }).click();
    await tap(/text="allow"/i);
    await expect.poll(() => whoCalls("5551111111"), { timeout: 30_000 }).toContain("Charlie Lake");
    const phonebook = readPhonebook();
    expect(phonebook).toContain("vnd.android.cursor.item/photo");
    for (const secret of ["Dana", "Teacher", "Example School", "charlie@example.org"])
      expect(phonebook).not.toContain(secret);
    await app.getByRole("switch", { name: "Phone Sync" }).click();
    await expect.poll(() => whoCalls("5551111111")).not.toContain("Charlie");
    await app.getByRole("switch", { name: "Phone Sync" }).click();
    await expect.poll(() => whoCalls("5551111111")).toContain("Charlie Lake");
    back();
    await expect(dialog(app, "Charlie Lake")).toHaveCount(0);

    // Without a connection, after a restart, with only the screen lock.
    disconnect();
    stop();
    app = await open();
    await refusePin();
    await expect(app.getByRole("heading", { name: "Unlock Rolodex" })).toBeVisible();
    shot("unlock");
    await press(app, "Unlock");
    await enterPin();
    await contact(app).click();
    await press(dialog(app, "Charlie Lake"), "Edit");
    await app.getByLabel("Email").fill("phone@example.org");
    await press(app, "Save");
    await expect(dialog(app, "Charlie Lake")).toContainText("phone@example.org");
    back();
    await expect(app.getByRole("status")).toHaveText(/1 Change Will Be Sent/);
    shot("waiting");

    connect(port);
    await look(app);
    await expect(app.getByRole("status")).toHaveCount(0);
    await look(browser);
    await press(browser, "Open Charlie Lake");
    await expect(dialog(browser, "Charlie Lake")).toContainText("phone@example.org");
    await browser.keyboard.press("Escape");
    await press(browser, "Unstar");
    await expect(browser.getByRole("button", { name: "Unstar" })).toHaveCount(0);
    await look(app);
    await expect(app.getByRole("button", { name: "Unstar" })).toHaveCount(0);

    await menu(app, "Sign Out");
    await press(app.getByRole("dialog"), "Sign Out");
    await expect(app.getByRole("button", { name: "Sign In" })).toBeVisible();
    await expect.poll(() => whoCalls("5551111111")).not.toContain("Charlie");
    stop();
    app = await open();
    await expect(app.getByRole("button", { name: "Sign In" })).toBeVisible();
    const left = await app.evaluate(async () => {
      const request = indexedDB.open("rolodex");
      const database = await new Promise<IDBDatabase>((resolve) => {
        request.onsuccess = () => resolve(request.result);
      });
      const entries = [...database.objectStoreNames].map((name) => {
        const store = database.transaction(name).objectStore(name);
        const [keys, values] = [store.getAllKeys(), store.getAll()];
        return new Promise<[string, unknown][]>((resolve) => {
          values.onsuccess = () =>
            resolve(keys.result.map((key, index) => [String(key), values.result[index]]));
        });
      });
      return (await Promise.all(entries)).flat();
    });
    // The version of the key stays, so that no server can bring back an earlier key, and the token
    // of the device, so that strangers who guess the password do not lock it out.
    expect(left).toEqual([
      [expect.stringMatching(/^device /), expect.any(String)],
      [expect.stringMatching(/^epoch /), expect.any(Number)],
    ]);
  } catch (reason) {
    shot("failure");
    throw reason;
  } finally {
    shell("rm", "-f", LETTER);
    uninstall();
    disconnect();
  }
});
