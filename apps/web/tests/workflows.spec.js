import { test, expect } from "@playwright/test";

async function fixture(page) {
  let unlocked = false,
    conflict = false;
  const records = [
    {
      id: "one",
      revision: 1,
      data: {
        name: "Charlie Lake",
        tags: ["School"],
        starred: true,
        work: "Teacher",
        employer: "Apple",
        numbers: ["5551111111"],
        custom: { Email: "charlie@example.org" },
      },
    },
  ];
  await page.route("**/api/**", async (route) => {
    const req = route.request(),
      url = new URL(req.url()),
      method = req.method(),
      body = req.postDataJSON();
    const reply = (json, status = 200) => route.fulfill({ json, status });
    if (url.pathname === "/api/session") {
      if (method === "POST") unlocked = body.code === "local";
      if (method === "DELETE") unlocked = false;
      return reply({ unlocked });
    }
    if (url.pathname === "/api/duplicates") return reply({ pairs: [] });
    const [, , , id, extra] = url.pathname.split("/");
    if (method === "POST") {
      const item = { id: "two", revision: 1, data: body.data };
      records.push(item);
      return reply(item, 201);
    }
    if (!id)
      return reply({
        records: records.filter(
          (record) =>
            !!record.data.archived ===
              (url.searchParams.get("archived") === "true") &&
            (!url.searchParams.has("q") ||
              record.data.met === url.searchParams.get("q")),
        ),
      });
    const item = records.find((record) => record.id === id);
    if (method === "PATCH") {
      if (conflict || body.revision !== item.revision)
        return reply({ error: "Stale revision" }, 412);
      Object.assign(item.data, body.changes);
      item.revision++;
    }
    if (extra === "links")
      return reply({
        links: item.data.relationships.map((link) => ({
          ...link,
          name:
            records.find((entry) => entry.id === link.id)?.data.name ||
            link.name,
        })),
      });
    return reply(item);
  });
  await page.goto("/");
  await page.getByLabel("Unlock Code").fill("local");
  await page.getByRole("button", { name: "Unlock" }).click();
  return {
    records,
    setConflict: (value) => {
      conflict = value;
    },
  };
}
const click = (page, name) =>
  page.getByRole("button", { name, exact: true }).click();
test("create, query, conflict, edit, link, archive and restore", async ({
  page,
}) => {
  const { setConflict, records } = await fixture(page);
  await click(page, "New Contact");
  await page.getByLabel("First Name").fill("Alex");
  await page.getByLabel("Where Met").fill("Festival");
  await click(page, "Save Contact");
  await click(page, "Edit");
  await page.getByLabel("Last Name").fill("West");
  setConflict(true);
  await page.getByRole("button", { name: "Save", exact: true }).first().click();
  await expect(page.getByRole("alert")).toHaveText("Stale revision");
  await expect(page.getByLabel("Last Name")).toHaveValue("West");
  setConflict(false);
  await page.getByRole("button", { name: "Save", exact: true }).first().click();
  await expect(page.getByRole("heading", { name: "Alex West" })).toBeVisible();
  await click(page.getByRole("dialog"), "Relationships");
  await click(page, "Add Relationship");
  await page.getByRole("combobox", { name: "Person" }).selectOption("one");
  await click(
    page.getByRole("dialog", { name: "Add Relationship" }),
    "Add Relationship",
  );
  await expect(
    page.getByRole("button", { name: "Open", exact: true }),
  ).toBeVisible();
  expect(records[1].data.relationships).toEqual([
    { type: "Friend", id: "one" },
  ]);
  await page.keyboard.press("Escape");
  await page.getByRole("searchbox").fill("Festival");
  await expect(
    page.getByRole("button", { name: "Open Charlie Lake" }),
  ).toHaveCount(0);
  await click(page, "Open Alex West");
  await click(page, "Archive");
  await expect(page.getByText("No Matching Contacts")).toBeVisible();
  await click(page, "Menu");
  await click(page, "Archived");
  await click(page, "Open Alex West");
  await click(page, "Restore");
  await expect(page.getByText("No Archived Contacts")).toBeVisible();
  await click(page, "Contacts");
  await click(page, "Open Alex West");
  expect(records[1].data.archived).toBe(false);
});
test("phone, dark theme, cards, map and lock", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await fixture(page);
  await click(page, "Menu");
  await click(page, "Settings");
  await click(page, "Dark");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "Dark");
  await page.keyboard.press("Escape");
  await click(page, "Cards");
  await click(page, "Open Charlie Lake");
  await expect(page.getByRole("dialog")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCSS("width", "390px");
  await page.keyboard.press("Escape");
  await click(page, "Relationships");
  await expect(page.getByText("You", { exact: true })).toBeVisible();
  await expect
    .poll(() => page.evaluate(() => document.body.scrollWidth))
    .toBeLessThanOrEqual(390);
  await click(page, "Menu");
  await click(page, "Lock Rolodex");
  await expect(page.getByLabel("Unlock Code")).toBeVisible();
});
test("import previews warnings and waits for explicit confirmation", async ({
  page,
}) => {
  await fixture(page);
  let applied = false;
  await page.route("**/api/import/**", (route) => {
    const body = route.request().postDataJSON();
    if (route.request().url().endsWith("/preview"))
      return route.fulfill({
        json: {
          format: "CSV",
          count: 1,
          names: ["Jess"],
          digest: "previewed",
          warnings: ["Only supported contact fields are imported."],
        },
      });
    applied = body.confirmed === true && body.digest === "previewed";
    return route.fulfill({ json: { ids: ["three"] } });
  });
  await click(page, "Menu");
  await click(page, "Import and Export");
  await page.locator("input[type=file]").setInputFiles({
    name: "contacts.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("name\nJess\n"),
  });
  await expect(
    page.getByText("Only supported contact fields are imported."),
  ).toBeVisible();
  expect(applied).toBe(false);
  await page
    .getByRole("button", { name: "Import", exact: true })
    .last()
    .click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(applied).toBe(true);
});

test("unverified replacements need an unchanged proposal and confirmation", async ({
  page,
}) => {
  await fixture(page);
  let writes = 0;
  await page.route("**/api/proposals/**", (route) => {
    if (route.request().url().endsWith("/preview"))
      return route.fulfill({
        json: {
          name: "Charlie Lake",
          current: { work: "Teacher" },
          changes: { work: "Principal" },
        },
      });
    if (route.request().postDataJSON().confirmed === true) writes++;
    return route.fulfill({ json: {} });
  });
  await click(page, "Menu");
  await click(page, "Review");
  await click(page, "Suggestions");
  const input = page.getByLabel("Proposal JSON");
  await input.fill('{"changes":{"work":"Principal"}}');
  await click(page, "Preview Changes");
  await expect(page.getByText("Unverified Suggestion")).toBeVisible();
  await input.fill('{"changes":{"work":"Principal"}} ');
  await expect(page.getByRole("button", { name: "Apply Changes" })).toHaveCount(
    0,
  );
  expect(writes).toBe(0);
  await click(page, "Preview Changes");
  await click(page, "Apply Changes");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(writes).toBe(1);
});
