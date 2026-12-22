import { existsSync, readFileSync } from "node:fs";
import { open, saveAs, startAssistant, startDriver } from "@linux/window";
import { expect, test } from "@playwright/test";
import { PASSWORD, start } from "@tests/rolodex";

const NAME = "Charlie Lake";

test("the app keeps its key in the password store and shares only what was chosen", async ({
  page: browser,
  baseURL,
}, testInfo) => {
  const { username } = await start(browser);
  const stopDriver = await startDriver();
  const assistant = startAssistant();
  const search = () => assistant.call("search", { query: "" });
  let app: Awaited<ReturnType<typeof open>> | undefined;
  try {
    await assistant.greet();
    const tools = await assistant.tools();
    expect(tools.map(({ name }: { name: string }) => name)).toEqual([
      "search",
      "lookup",
      "propose",
    ]);
    expect((await search()).text).toContain("not open");

    app = await open();
    await app.fill("Address", baseURL ?? "");
    await app.press("Continue");
    await app.fill("Username", username);
    await app.fill("Password", PASSWORD);
    await app.press("Sign In");
    await app.see(NAME);
    await app.shot("contacts");
    expect(await search()).toMatchObject({ isError: true });
    expect((await search()).text).toContain("Nothing Is Shared");

    await app.press("Menu");
    await app.press("Settings");
    await app.press("Assistant");
    await app.fill("Add a Contact", "charlie");
    await app.press(`Share ${NAME}`);
    await app.press("Name");
    await app.press("Employer");
    await app.shot("assistant");
    const { matches } = JSON.parse((await search()).text);
    expect(matches).toEqual([{ id: matches[0].id, revision: 1, name: NAME }]);
    const [{ id, revision }] = matches;
    const { fields } = JSON.parse((await assistant.call("lookup", { id })).text);
    expect(Object.keys(fields).sort()).toEqual(["employer", "name"]);
    const suggest = (changes: object) => assistant.call("propose", { id, revision, changes });
    expect(await suggest({ notes: "Hi" })).toMatchObject({ isError: true });
    expect(await suggest({ work: "Painter" })).toMatchObject({ isError: true });
    const suggestion = await suggest({ employer: "Example Harbor" });
    expect(JSON.parse(suggestion.text)).toMatchObject({ status: "unverified_proposal", revision });
    expect(JSON.parse((await search()).text).matches[0].revision).toBe(revision);

    const file = testInfo.outputPath("contacts.json");
    await app.press("Menu");
    await app.press("Import and Export");
    await app.press("Export");
    await app.press("I Will Keep This File Private");
    await app.press("Export");
    saveAs(file);
    await expect.poll(() => existsSync(file) && readFileSync(file, "utf8")).toContain(NAME);
    await app.press("Close");

    // The key is in the password store, so the next start asks for nothing.
    await app.close();
    await expect.poll(async () => (await search()).text).toContain("not open");
    app = await open();
    await app.see(NAME);
    await expect.poll(async () => (await search()).text).toContain(NAME);

    // Locking forgets it, and an assistant gets nothing.
    await app.press("Menu");
    await app.press("Lock Rolodex");
    await app.see("Unlock Rolodex");
    const refused = await search();
    expect(refused).toMatchObject({ isError: true });
    expect(refused.text).not.toContain(NAME);
    await app.close();
    app = await open();
    await app.see("Sign In");
    await app.shot("sign-in");
  } catch (reason) {
    await app?.shot("failure").catch(() => {});
    throw reason;
  } finally {
    await app?.close().catch(() => {});
    assistant.stop();
    stopDriver();
  }
});
