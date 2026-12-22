import { expect, type Page, test } from "@playwright/test";

const MENU = { name: "menu.txt", mime: "text/plain", data: "YWJj" };
const LAKE = {
  id: "lake",
  revision: 1,
  data: { name: "Charlie Lake", tags: ["School"], attachments: [MENU] },
};

/** The parts of the Android app the page talks to, and a service with one contact. */
async function open(page: Page, connected: boolean) {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript((known) => {
    const phone = {
      connected: known,
      answers: {} as Record<string, object>,
      asked: [] as object[],
    };
    const port = {
      onmessage: null as ((event: { data: string }) => void) | null,
      postMessage(text: string) {
        const { id, ...request } = JSON.parse(text);
        phone.asked.push(request);
        const usual = {
          status: { connected: phone.connected, fingerprint: true },
          connect: { code: "local" },
          unlock: { code: "local" },
        }[request.action as string];
        const answer = phone.answers[request.action] ?? usual ?? {};
        setTimeout(() => port.onmessage?.({ data: JSON.stringify({ id, ...answer }) }));
      },
    };
    Object.assign(window, { rolodexPhone: port, phone });
  }, connected);
  let unlocked = false;
  await page.route("**/api/**", async (route) => {
    const request = route.request();
    const { pathname } = new URL(request.url());
    if (pathname === "/api/session") {
      if (request.method() === "POST") unlocked = request.postDataJSON().code === "local";
      return route.fulfill({ json: { unlocked } });
    }
    if (pathname === "/api/export") return route.fulfill({ json: { contacts: [LAKE.data] } });
    if (pathname === "/api/contacts") return route.fulfill({ json: { records: [LAKE] } });
    if (pathname !== "/api/overview") return route.fulfill({ json: LAKE });
    const facets = { met: [], tag: [], relationship: [], employer: [], city: [], hasCustom: [] };
    return route.fulfill({
      json: { records: [LAKE], links: {}, facets, duplicates: [], relationshipPairs: [] },
    });
  });
  await page.goto("/");
}

interface Phone {
  connected: boolean;
  answers: Record<string, object>;
  asked: object[];
}
const asked = (page: Page) =>
  page.evaluate(() => (window as unknown as { phone: Phone }).phone.asked);
const answer = (page: Page, action: string, reply: object) =>
  page.evaluate(
    ([name, value]) => {
      (window as unknown as { phone: Phone }).phone.answers[name as string] = value as object;
    },
    [action, reply]
  );
const back = (page: Page) => page.evaluate(() => window.rolodexBack?.());
const contact = (page: Page) => page.getByRole("button", { name: "Open Charlie Lake" });

test("connects a phone with the key file", async ({ page }) => {
  await open(page, false);
  await page.getByLabel("Server Address").fill("https://rolodex.example.org");
  await page.getByLabel("Token").fill("token");
  const file = page.getByLabel("Key File");
  await file.setInputFiles({ name: "notes", mimeType: "text/plain", buffer: Buffer.from("no") });
  await page.getByRole("button", { name: "Connect" }).click();
  await expect(page.getByRole("alert")).toHaveText("This Is Not a Rolodex Key File");
  const key = Buffer.alloc(32, 7);
  await file.setInputFiles({ name: "key", mimeType: "application/octet-stream", buffer: key });
  await page.getByRole("button", { name: "Connect" }).click();
  await expect(contact(page)).toBeVisible();
  expect(await asked(page)).toContainEqual({
    action: "connect",
    vault: { url: "https://rolodex.example.org", token: "token", key: key.toString("base64") },
  });
});

test("unlocks with the phone, and stays locked when the owner cancels", async ({ page }) => {
  await open(page, true);
  await answer(page, "unlock", { error: "" });
  await page.getByRole("button", { name: "Use Screen Lock" }).click();
  await expect(page.getByRole("button", { name: "Unlock With Fingerprint" })).toBeEnabled();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await answer(page, "unlock", { code: "local" });
  await page.getByRole("button", { name: "Unlock With Fingerprint" }).click();
  await expect(contact(page)).toBeVisible();
  const requests = await asked(page);
  expect(requests).toContainEqual({ action: "unlock", screenLock: true });
  expect(requests).toContainEqual({ action: "unlock", screenLock: false });
  // The bars follow the page once it opens.
  expect(requests.at(-1)).toMatchObject({ action: "bars", color: "#f4f1ea", dark: false });
});

test("the back button closes what is open, then leaves the app", async ({ page }) => {
  await open(page, true);
  await page.getByRole("button", { name: "Unlock With Fingerprint" }).click();
  await expect(contact(page)).toBeVisible();
  expect(await back(page)).toBe(false);

  await page.getByRole("button", { name: "Menu" }).click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Privacy and Assistant" }).click();
  await page.getByRole("button", { name: "Disconnect" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  expect(await back(page)).toBe(true);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  expect(await back(page)).toBe(true);
  await expect(contact(page)).toBeVisible();

  await contact(page).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await back(page);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await back(page)).toBe(false);
});

test("saves an export through the phone, and disconnects", async ({ page }) => {
  await open(page, true);
  await page.getByRole("button", { name: "Unlock With Fingerprint" }).click();
  await page.getByRole("button", { name: "Menu" }).click();
  await page.getByRole("button", { name: "Import and Export" }).click();
  await page.getByRole("button", { name: "Export", exact: true }).click();
  await page.getByRole("switch", { name: "I Will Keep This File Private" }).click();
  await page.getByRole("button", { name: "Export", exact: true }).last().click();
  await expect
    .poll(async () => (await asked(page)).at(-1))
    .toMatchObject({
      action: "save",
      name: "rolodex-contacts.json",
      mime: "application/json",
      data: Buffer.from(JSON.stringify({ contacts: [LAKE.data] })).toString("base64"),
    });
  await back(page);

  await page.getByRole("button", { name: "Menu" }).click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Privacy and Assistant" }).click();
  await page.getByRole("button", { name: "Disconnect" }).click();
  await page.evaluate(() => {
    (window as unknown as { phone: Phone }).phone.connected = false;
  });
  await page.getByRole("dialog").getByRole("button", { name: "Disconnect" }).click();
  await expect(page.getByRole("heading", { name: "Connect This Phone" })).toBeVisible();
  expect(await asked(page)).toContainEqual({ action: "forget" });
});

test("saves an attached file through the phone", async ({ page }) => {
  await open(page, true);
  await page.getByRole("button", { name: "Unlock With Fingerprint" }).click();
  await contact(page).click();
  await page.getByRole("button", { name: /^Notes and Files/ }).click();
  await page.getByRole("link", { name: MENU.name }).click();
  await expect.poll(async () => (await asked(page)).at(-1)).toEqual({ action: "save", ...MENU });
  await answer(page, "save", { error: "Cannot Save the File" });
  await page.getByRole("link", { name: MENU.name }).click();
  await expect(page.getByRole("alert")).toHaveText("Cannot Save the File");
});
