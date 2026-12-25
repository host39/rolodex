import { expect, type Route, test } from "@playwright/test";
import { dialog, importFile, menu, press, start } from "@tests/rolodex";

test("creates, links, archives, restores and deletes", async ({ page }) => {
  await start(page);
  await press(page, "New Contact");
  await page.getByLabel("First Name").fill("Alex");
  await page.getByLabel("Where Met").fill("Festival");
  await press(page, "Save Contact");
  await press(page, "Edit");
  await page.getByLabel("Last Name").fill("West");
  await press(page, "Save");
  const drawer = dialog(page, "Alex West");
  await expect(drawer.getByRole("heading", { name: "Alex West" })).toBeVisible();

  await page.keyboard.press("r");
  const relationship = dialog(page, "Add Relationship");
  await relationship.getByLabel("Person").fill("charlie");
  await relationship.getByRole("button", { name: /Charlie Lake.*Teacher/ }).click();
  await press(relationship, "Add Relationship");
  await expect(drawer.getByText("Alex’s Friend")).toBeVisible();

  await page.keyboard.press("Shift+A");
  await press(dialog(page, "Archive Alex West?"), "Archive");
  await expect(page.getByRole("button", { name: "Open Alex West" })).toHaveCount(0);
  await menu(page, "Archived");
  await press(page, "Restore Alex West");
  await expect(page.getByText("Alex West")).toHaveCount(0);

  await press(page, "Contacts");
  await press(page, "Archive Alex West");
  await press(dialog(page, "Archive Alex West?"), "Archive");
  await menu(page, "Archived");
  await press(page, "Delete Alex West Forever");
  await page.getByRole("dialog").getByRole("button", { name: "Delete Forever" }).click();
  await expect(page.getByText("Alex West")).toHaveCount(0);
});

test("searches and filters", async ({ page }) => {
  await start(page);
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
});

test("sorts and filters by when contacts were added and edited", async ({ page }) => {
  // The jump in time would lock the page.
  await page.addInitScript(() =>
    localStorage.setItem("rolodex.preferences", JSON.stringify({ lockAfter: 0 }))
  );
  await start(page);
  const names = page.locator("[data-contact] .name");
  await page.clock.setFixedTime(Date.now() + 40 * 24 * 60 * 60 * 1000);
  await press(page, "New Contact");
  await page.getByLabel("First Name").fill("Zoe");
  await press(page, "Save Contact");
  await expect(dialog(page, "Zoe").getByText(/^Added .* · Last Edited/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(names.last()).toHaveText("Zoe");
  await press(page, "A to Z");
  await press(page, "Recently Added");
  await expect(names).toHaveText([/^Charlie Lake/, "Zoe", "Dana R", "Dana Reed"]);

  await press(page, "More Filters");
  const more = dialog(page, "More Filters");
  await more.getByLabel("Last Edited").selectOption("Past Week");
  await press(more, "Show 1 Contact");
  await expect(names).toHaveText(["Zoe"]);
});

test("finds mistakes and puts them right", async ({ page }) => {
  await start(page);
  const contacts = [
    { name: "Ann", tags: ["Climbing"] },
    { name: "Ben", tags: ["Climbing"], custom: { Email: "ben at example" } },
    { name: "Cy", tags: ["climbing"] },
  ];
  await importFile(page, "Rolodex File", JSON.stringify({ contacts }));
  await expect(page.getByText(/2 Probable Mistakes/)).toBeVisible();
  await press(page, "Review");
  const review = dialog(page, "Review");
  const row = (name: string) => review.getByRole("row", { name: new RegExp(`^${name} `) });
  await expect(row("Ben")).toContainText("ben at example");
  await press(row("Cy"), "Fix");
  await expect(row("Cy")).toHaveCount(0);
  await press(row("Ben"), "Edit");
  await expect(page.getByRole("dialog", { name: /Edit/ }).getByLabel("Email")).toHaveValue(
    "ben at example"
  );
});

test("announces birthdays", async ({ page }) => {
  await page.clock.setFixedTime("2026-06-15T10:00:00");
  await start(page);
  const contacts = [
    { name: "Ann", dates: { Birthday: "1990-06-15" } },
    { name: "Ben", dates: { Birthday: "1991-06-20" } },
  ];
  await importFile(page, "Rolodex File", JSON.stringify({ contacts }));
  const banner = page.getByRole("region", { name: "Birthdays" });
  await expect(banner.getByRole("button", { name: "Ann Today" })).toBeVisible();
  await expect(banner.getByText("Ben")).toHaveCount(0);
  await press(banner, "Close");
  await expect(banner).toHaveCount(0);

  await menu(page, "Settings");
  await page.getByLabel("Birthday Reminders").selectOption("7 Days Before");
  await press(page, "Contacts");
  await banner.getByRole("button", { name: "Ben 20 Jun" }).click();
  await expect(dialog(page, "Ben")).toBeVisible();
});

test("saves filters as a view, renames it and removes it", async ({ page }) => {
  await start(page);
  const view = (name: string) =>
    page.locator(".filters").getByRole("button", { name, exact: true });
  const more = dialog(page, "More Filters");
  await press(page, "More Filters");
  await expect(more.getByRole("switch", { name: "Save as a View" })).toHaveCount(0);
  await more.getByLabel("Phone Sync").selectOption("Off");
  await more.getByRole("switch", { name: "Save as a View" }).click();
  await expect(more.getByLabel("Name of the View")).toHaveValue("Phone Sync: Off");
  await more.getByLabel("Name of the View").fill("Not on My Phone");
  await more.getByRole("button", { name: /^Show \d/ }).click();
  await expect(view("Not on My Phone")).toHaveAttribute("aria-pressed", "true");
  await view("Not on My Phone").click();
  await expect(view("Remove Phone Sync")).toHaveCount(0);
  await expect(view("Not on My Phone")).toHaveAttribute("aria-pressed", "false");
  expect(await page.evaluate(() => JSON.stringify({ ...localStorage }))).not.toContain("My Phone");

  await view("Not on My Phone").click();
  await press(page, "More Filters");
  await more.getByLabel("Name of the View").fill("Elsewhere");
  await more.getByRole("button", { name: /^Show \d/ }).click();
  await expect(view("Elsewhere")).toBeVisible();
  await expect(view("Not on My Phone")).toHaveCount(0);

  await press(page, "More Filters");
  await more.getByRole("switch", { name: "Save as a View" }).click();
  await more.getByRole("button", { name: /^Show \d/ }).click();
  await expect(view("Elsewhere")).toHaveCount(0);
  await expect(view("Remove Phone Sync")).toBeVisible();
});

test("labels a selection and merges only after a choice", async ({ page }) => {
  await start(page);
  await page.getByRole("checkbox", { name: "Select Dana Reed" }).check();
  await page.getByRole("checkbox", { name: "Select Dana R", exact: true }).check();
  const bar = page.getByRole("toolbar", { name: "Selected Contacts" });
  await press(bar, "Add Label");
  const label = dialog(page, "Label 2 Contacts");
  await press(label, "School");
  await press(label, "Add Label");
  await expect(bar).toHaveCount(0);

  await page.getByRole("checkbox", { name: "Select Dana Reed" }).check();
  await page.getByRole("checkbox", { name: "Select Dana R", exact: true }).check();
  await press(bar, "Merge");
  const review = dialog(page, "Review");
  await expect(review.getByText("Adds Phone")).toBeVisible();
  await press(review, "Merge Into Dana Reed");
  await expect(review.getByRole("button", { name: /^Merge/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Open Dana R", exact: true })).toHaveCount(0);
  await press(page, "Open Dana Reed");
  await expect(dialog(page, "Dana Reed").getByText("5552222222")).toBeVisible();
  await expect(dialog(page, "Dana Reed").getByText("School")).toBeVisible();
});

test("phone, dark theme, cards, map and lock", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await start(page);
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
  await expect(page.getByLabel("Password")).toBeVisible();
  await expect(page.getByText("Charlie Lake")).toHaveCount(0);
});

test("import shows warnings and waits for confirmation", async ({ page }) => {
  await start(page);
  await menu(page, "Import and Export");
  await page.getByRole("radio", { name: /CSV File/ }).check();
  await page.locator("input[type=file]").setInputFiles({
    name: "contacts.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("name\nJess\n"),
  });
  await expect(page.getByText(/^Only the Fields That Rolodex Knows/)).toBeVisible();
  await press(page, "Cancel");
  await expect(page.getByRole("button", { name: "Open Jess" })).toHaveCount(0);
  await importFile(page, "CSV File", "name\nJess\n");
  await expect(page.getByRole("button", { name: "Open Jess" })).toBeVisible();
});

test("a suggestion is compared first and saved only when used", async ({ page }) => {
  await start(page);
  const id = await page.locator("[data-contact]").first().getAttribute("data-contact");
  const proposal = { status: "unverified_proposal", id, revision: 1, changes: { work: "Pilot" } };
  await page.keyboard.press("g");
  await page.keyboard.press("r");
  const review = dialog(page, "Review");
  await press(review, "Suggestions");
  const paste = review.getByLabel("Or Paste It Here");
  await paste.fill(JSON.stringify({ ...proposal, changes: { notes: "Changed" } }));
  await press(review, "Compare");
  await expect(review.getByRole("alert")).toBeVisible();
  await paste.fill(JSON.stringify(proposal));
  await press(review, "Compare");
  await expect(review.getByText("Suggested, Not Verified")).toBeVisible();
  await expect(review.getByText("Teacher")).toBeVisible();
  await press(review, "Use");
  await expect(review.getByRole("status")).toHaveText("Saved to Charlie Lake");
});

test("a pending save cannot be dismissed", async ({ page }) => {
  await start(page);
  for (const editing of [false, true]) {
    const savedName = editing ? "Patient Updated" : "Patient Contact";
    let release = () => {};
    let started = () => {};
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    const arrived = new Promise<void>((resolve) => {
      started = resolve;
    });
    const handler = async (route: Route) => {
      if (route.request().method() === "POST") {
        started();
        await held;
      }
      await route.continue();
    };
    await page.route("**/api/v1/records", handler);
    try {
      if (editing) await press(dialog(page, "Patient Contact"), "Edit");
      else await press(page, "New Contact");
      const editor = dialog(page, editing ? "Edit Patient Contact" : "New Contact");
      await editor.getByLabel("First Name").fill("Patient");
      await editor.getByLabel("Last Name").fill(editing ? "Updated" : "Contact");
      await press(editor, editing ? "Save" : "Save Contact");
      await arrived;
      await expect(editor.getByRole("button", { name: "Cancel", exact: true })).toBeDisabled();
      if (!editing) {
        await expect(editor.getByRole("button", { name: "Close", exact: true })).toBeDisabled();
      }
      await expect(editor.getByRole("status")).toHaveText("Saving…");
      await page.keyboard.press("Escape");
      await expect(editor).toBeVisible();
      release();
      await expect(dialog(page, savedName).getByRole("heading", { name: savedName })).toBeVisible();
    } finally {
      release();
      await page.unroute("**/api/v1/records", handler);
    }
  }
});
