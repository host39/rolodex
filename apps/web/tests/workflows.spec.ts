import { expect, type Locator, type Page, test } from "@playwright/test";
import type { Contact, ContactData, Link } from "@web/types";

const PEOPLE: ContactData[] = [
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

/** Answers like the local service, for the parts these tests use. */
async function unlock(page: Page) {
  const records: Contact[] = PEOPLE.map((data, index) => ({
    id: `person-${index}`,
    revision: 1,
    data: structuredClone(data),
  }));
  const service = { records, conflict: false, overviews: 0, searches: [] as URLSearchParams[] };
  let unlocked = false;

  const linksOf = (person: Contact): Link[] =>
    (person.data.relationships ?? []).map((link, index) => {
      const name = "name" in link ? link.name : records.find(({ id }) => id === link.id)?.data.name;
      const id = "id" in link ? { id: link.id } : {};
      const label = `${link.type} of ${name}`;
      return {
        type: link.type,
        name: name ?? "",
        label,
        owner: person.id,
        revision: person.revision,
        index,
        ...id,
      };
    });
  const facet = (values: string[]) =>
    [...new Set(values)].map((value) => ({
      value,
      count: values.filter((item) => item === value).length,
    }));

  const search = (query: URLSearchParams) => {
    service.searches.push(query);
    const archived = query.get("archived") === "true";
    const text = query.get("q")?.toLowerCase() ?? "";
    const tags = query.getAll("tag");
    return records.filter(
      ({ data }) =>
        Boolean(data.archived) === archived &&
        JSON.stringify(data).toLowerCase().includes(text) &&
        (!tags.length || tags.some((tag) => data.tags?.includes(tag)))
    );
  };
  const overview = () => {
    service.overviews++;
    const active = records.filter(({ data }) => !data.archived);
    return {
      records: active,
      links: Object.fromEntries(active.map((person) => [person.id, linksOf(person)])),
      facets: {
        tag: facet(active.flatMap(({ data }) => data.tags ?? [])),
        met: facet(active.flatMap(({ data }) => data.met ?? [])),
        relationship: [],
        employer: [],
        city: [],
        hasCustom: [],
      },
      duplicates: active.some(({ id }) => id === "person-2")
        ? [{ left: "person-1", right: "person-2", reasons: ["Similar Name"] }]
        : [],
      relationshipPairs: [["Friend", "Friend"]],
    };
  };
  const change = (person: Contact, changes: object) => {
    const data = Object.entries({ ...person.data, ...changes }).filter(
      ([, value]) => value !== null
    );
    person.data = Object.fromEntries(data) as unknown as ContactData;
    person.revision++;
  };

  await page.route("**/api/**", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const method = request.method();
    const body = request.postDataJSON();
    const reply = (json: unknown, status = 200) => route.fulfill({ json, status });
    if (url.pathname === "/api/session") {
      if (method === "POST") unlocked = body.code === "local";
      if (method === "DELETE") unlocked = false;
      return reply({ unlocked });
    }
    if (url.pathname === "/api/overview") return reply(overview());
    const id = url.pathname.split("/")[3];
    if (!id && method === "POST") {
      const person = { id: "created", revision: 1, data: body.data };
      records.push(person);
      return reply(person, 201);
    }
    if (!id) return reply({ records: search(url.searchParams) });
    const person = records.find((record) => record.id === id);
    if (!person) return reply({ error: "Contact not found" }, 404);
    if (method !== "GET" && (service.conflict || body.revision !== person.revision))
      return reply({ error: "This contact changed elsewhere" }, 412);
    if (method === "PATCH") change(person, body.changes);
    if (method === "DELETE") {
      expect(body.confirmed).toBe(true);
      records.splice(records.indexOf(person), 1);
      return reply({});
    }
    return reply(person);
  });
  await page.route("**/api/duplicates/plan", (route) =>
    route.fulfill({
      json: {
        changes: { numbers: ["5552222222"] },
        conflicts: ["name"],
        primaryRevision: 1,
        secondaryRevision: 1,
      },
    })
  );
  await page.route("**/api/duplicates/merge", (route) => {
    const body = route.request().postDataJSON();
    expect(body).toMatchObject({ confirmed: true, primaryRevision: 1, secondaryRevision: 1 });
    for (const { id, data } of records) if (id === body.secondary) data.archived = true;
    return route.fulfill({ json: records.find(({ id }) => id === body.primary) });
  });
  await page.goto("/");
  await page.getByLabel("Unlock Code").fill("local");
  await press(page, "Unlock");
  await expect(page.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();
  return service;
}

const press = (area: Page | Locator, name: string) =>
  area.getByRole("button", { name, exact: true }).click();
const dialog = (page: Page, name: string) => page.getByRole("dialog", { name });
async function menu(page: Page, name: string) {
  await press(page, "Menu");
  await press(page, name);
}

test("creates, edits after a conflict, links, archives, restores and deletes", async ({ page }) => {
  const service = await unlock(page);
  await press(page, "New Contact");
  await page.getByLabel("First Name").fill("Alex");
  await page.getByLabel("Where Met").fill("Festival");
  await press(page, "Save Contact");

  await press(page, "Edit");
  await page.getByLabel("Last Name").fill("West");
  service.conflict = true;
  await press(page, "Save");
  await expect(page.getByRole("alert")).toHaveText("This contact changed elsewhere");
  await expect(page.getByLabel("Last Name")).toHaveValue("West");
  service.conflict = false;
  await press(page, "Save");
  const drawer = dialog(page, "Alex West");
  await expect(drawer.getByRole("heading", { name: "Alex West" })).toBeVisible();

  await page.keyboard.press("r");
  const relationship = dialog(page, "Add Relationship");
  await relationship.getByLabel("Person").fill("charlie");
  await relationship.getByRole("button", { name: /Charlie Lake.*Teacher/ }).click();
  await press(relationship, "Add Relationship");
  await expect(drawer.getByText("Alex’s Friend")).toBeVisible();
  const alex = service.records.find(({ id }) => id === "created");
  expect(alex?.data.relationships).toEqual([{ type: "Friend", id: "person-0" }]);

  await page.keyboard.press("Shift+A");
  await press(dialog(page, "Archive Alex West?"), "Archive");
  await expect(page.getByRole("button", { name: "Open Alex West" })).toHaveCount(0);
  await menu(page, "Archived");
  await press(page, "Restore Alex West");
  await expect(page.getByText("Alex West")).toHaveCount(0);
  expect(alex?.data.archived).toBe(false);

  await press(page, "Contacts");
  await press(page, "Archive Alex West");
  await press(dialog(page, "Archive Alex West?"), "Archive");
  await menu(page, "Archived");
  await press(page, "Delete Alex West Forever");
  expect(service.records).toHaveLength(4);
  await page.getByRole("dialog").getByRole("button", { name: "Delete Forever" }).click();
  await expect(page.getByText("Alex West")).toHaveCount(0);
  expect(service.records).toHaveLength(3);
});

test("searches and filters through the local service", async ({ page }) => {
  const service = await unlock(page);
  await page.keyboard.press("Control+k");
  await page.keyboard.type("festival");
  await expect(page.getByText("Contacts · 1")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Open Dana Reed" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Open Charlie Lake" })).toHaveCount(0);
  await press(page, "Clear");

  await press(page, "Label");
  await page.getByRole("checkbox", { name: "School" }).check();
  await page.getByRole("checkbox", { name: "Work" }).check();
  await press(page, "Show 2");
  await expect(page.getByRole("button", { name: "Open Dana R", exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Open Dana Reed" })).toBeVisible();
  expect(service.searches.at(-1)?.getAll("tag")).toEqual(["School", "Work"]);
});

test("labels a selection and merges only after a choice", async ({ page }) => {
  const service = await unlock(page);
  await page.getByRole("checkbox", { name: "Select Dana Reed" }).check();
  await page.getByRole("checkbox", { name: "Select Dana R", exact: true }).check();
  const bar = page.getByRole("toolbar", { name: "Selected Contacts" });
  await press(bar, "Add Label");
  const label = dialog(page, "Label 2 Contacts");
  await press(label, "School");
  const before = service.overviews;
  await press(label, "Add Label");
  await expect(bar).toHaveCount(0);
  await expect.poll(() => service.overviews).toBe(before + 1);
  expect(service.records[1].data.tags).toEqual(["Work", "School"]);
  expect(service.records[2].data.tags).toEqual(["School"]);

  await page.keyboard.press("g");
  await page.keyboard.press("r");
  const review = dialog(page, "Review");
  await expect(review.getByText("Adds Phone")).toBeVisible();
  expect(service.records[2].data.archived).toBeUndefined();
  for (const person of service.records) person.revision = 1;
  await press(review, "Merge Into Dana Reed");
  await expect(review.getByRole("button", { name: /^Merge/ })).toHaveCount(0);
  expect(service.records[2].data.archived).toBe(true);
});

test("phone, dark theme, cards, map and lock", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await unlock(page);
  await menu(page, "Settings");
  await press(page, "Dark");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "Dark");
  const tabs = page.getByRole("navigation", { name: "Pages" });
  await press(tabs, "Contacts");
  await press(page, "Cards");
  await press(page, "Open Charlie Lake");
  await expect(page.getByRole("dialog")).toHaveCSS("width", "390px");
  await page.keyboard.press("Escape");
  await press(tabs, "Relationships");
  await expect(page.getByText("You", { exact: true }).last()).toBeVisible();
  await press(tabs, "Review");
  await expect(page.getByRole("heading", { name: "Review" })).toBeVisible();
  expect(await page.evaluate(() => document.body.scrollWidth)).toBeLessThanOrEqual(390);
  await menu(page, "Lock Rolodex");
  await expect(page.getByLabel("Unlock Code")).toBeVisible();
});

test("import shows warnings and waits for confirmation", async ({ page }) => {
  await unlock(page);
  let applied: unknown;
  await page.route("**/api/import/**", (route) => {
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
    applied = route.request().postDataJSON();
    return route.fulfill({ json: { ids: ["three"] } });
  });
  await menu(page, "Import and Export");
  await page.getByRole("radio", { name: /CSV File/ }).check();
  await page.locator("input[type=file]").setInputFiles({
    name: "contacts.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("name\nJess\n"),
  });
  await expect(page.getByText("Only supported contact fields are imported.")).toBeVisible();
  expect(applied).toBeUndefined();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: /^Import/ })
    .last()
    .click();
  await expect.poll(() => applied).toMatchObject({ confirmed: true, digest: "previewed" });
});

test("a suggestion is compared first and saved only when used", async ({ page }) => {
  await unlock(page);
  const saved: unknown[] = [];
  await page.route("**/api/proposals/**", (route) => {
    if (route.request().url().endsWith("/preview"))
      return route.fulfill({
        json: {
          id: "person-0",
          name: "Charlie Lake",
          current: { work: "Teacher" },
          changes: { work: "Principal" },
        },
      });
    saved.push(route.request().postDataJSON());
    return route.fulfill({ json: { id: "person-0", revision: 2, data: PEOPLE[0] } });
  });
  await press(page, "Review");
  const review = dialog(page, "Review");
  await press(review, "Suggestions");
  const proposal = '{"changes":{"work":"Principal"}}';
  await review.getByLabel("Or Paste It Here").fill(proposal);
  await press(review, "Compare");
  await expect(review.getByText("Suggested, Not Verified")).toBeVisible();
  await expect(review.getByText("Principal")).toBeVisible();
  expect(saved).toHaveLength(0);
  await press(review, "Use");
  await expect(review.getByRole("status")).toHaveText("Saved to Charlie Lake");
  expect(saved).toEqual([{ text: proposal, confirmed: true }]);
});

test("a relationship is removed only from the revision on screen", async ({ page }) => {
  const service = await unlock(page);
  const [lake] = service.records;
  lake.data.relationships = [
    { type: "Friend", name: "Ada" },
    { type: "Friend", name: "Bea" },
  ];
  await page.reload();
  await expect(page.getByRole("button", { name: "Open Charlie Lake" })).toBeVisible();

  // Another device removes Ada, so Bea moves to the first place before the list is read again.
  lake.data.relationships = [{ type: "Friend", name: "Bea" }];
  lake.revision++;
  await press(page, "Open Charlie Lake");
  const drawer = dialog(page, "Charlie Lake");
  await drawer.getByRole("button", { name: /^Relationships/ }).click();
  await press(drawer, "Remove Ada");
  const question = dialog(page, "Remove This Relationship?");
  await press(question, "Remove");
  await expect(question.getByRole("alert")).toBeVisible();
  expect(lake.data.relationships).toHaveLength(1);

  await press(question, "Cancel");
  await expect(drawer.getByRole("button", { name: "Remove Ada" })).toHaveCount(0);
  await press(drawer, "Remove Bea");
  await press(question, "Remove");
  await expect(drawer.getByText("0 People")).toBeVisible();
  expect(lake.data.relationships).toBeUndefined();
});

test("locking hides the contacts when the service does not answer", async ({ page }) => {
  await unlock(page);
  await page.route("**/api/session", (route) => route.abort());
  await menu(page, "Lock Rolodex");
  await expect(page.getByLabel("Unlock Code")).toBeVisible();
  await expect(page.getByRole("button", { name: "Open Charlie Lake" })).toHaveCount(0);
});
