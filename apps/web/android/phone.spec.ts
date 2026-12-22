import {
  back,
  connect,
  disconnect,
  enterPin,
  install,
  open,
  refusePin,
  saveDownload,
  shell,
  shot,
  stop,
} from "@android/phone";
import { expect, type Page, test } from "@playwright/test";
import { dialog, menu, PASSWORD, press, start } from "@tests/rolodex";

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
  await press(browser, "Save");
  await expect(dialog(browser, "Charlie Lake").getByRole("button", { name: "Edit" })).toBeVisible();
  await browser.keyboard.press("Escape");

  const uninstall = install();
  try {
    connect(port);
    let app = await open();
    await expect(app.getByRole("heading", { name: "Connect to Your Server" })).toBeVisible();
    shot("server");
    await app.getByLabel("Address").fill(`http://127.0.0.1:${port}`);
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
    await expect(app.getByRole("status")).toHaveText(/1 Contact Will Be Sent/);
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
    stop();
    app = await open();
    await expect(app.getByRole("button", { name: "Sign In" })).toBeVisible();
    const left = await app.evaluate(async () => {
      const request = indexedDB.open("rolodex");
      const database = await new Promise<IDBDatabase>((resolve) => {
        request.onsuccess = () => resolve(request.result);
      });
      const counts = [...database.objectStoreNames].map((name) => {
        const count = database.transaction(name).objectStore(name).count();
        return new Promise<number>((resolve) => {
          count.onsuccess = () => resolve(count.result);
        });
      });
      return Promise.all(counts);
    });
    expect(left.every((count) => count === 0)).toBe(true);
  } catch (reason) {
    shot("failure");
    throw reason;
  } finally {
    shell("rm", "-f", LETTER);
    uninstall();
    disconnect();
  }
});
