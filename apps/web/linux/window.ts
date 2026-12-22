import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { expect } from "@playwright/test";

const APP = process.env.ROLODEX_APP ?? "../../packages/native/target/debug/rolodex";
const SHOTS = process.env.ROLODEX_SCREENSHOTS ?? "test-results/linux";
const DRIVER = "http://127.0.0.1:4455";
/** The name of an element in the answers of a WebDriver. */
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

async function ask(method: string, path: string, body?: unknown) {
  const response = await fetch(DRIVER + path, {
    method,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const { value } = await response.json();
  if (!response.ok) throw Error(`${path}: ${value.error} ${value.message}`);
  return value;
}

/** WebKitGTK's own way to use an app like a person does. */
export async function startDriver() {
  const driver = spawn("WebKitWebDriver", ["--port=4455"], {
    env: { ...process.env, TAURI_WEBVIEW_AUTOMATION: "true" },
    stdio: "ignore",
  });
  await expect(() => ask("GET", "/status")).toPass({ timeout: 10_000 });
  return () => driver.kill();
}

/** Runs in the page. The last match is the one on top. */
const FIND = `
  const [kind, name] = arguments;
  const named = (element) =>
    [element.ariaLabel, element.innerText, element.labels?.[0]?.innerText]
      .some((text) => text?.trim().split("\\n")[0] === name);
  return [...document.querySelectorAll(kind)]
    .findLast((element) => element.checkVisibility() && !element.disabled && named(element));`;

/** Opens the app. */
export async function open() {
  const options = { "webkitgtk:browserOptions": { binary: APP, args: [] } };
  const { sessionId } = await ask("POST", "/session", { capabilities: { alwaysMatch: options } });
  const session = `/session/${sessionId}`;
  const run = (script: string, ...args: unknown[]) =>
    ask("POST", `${session}/execute/sync`, { script, args });
  async function find(kind: string, name: string): Promise<string> {
    let found: Record<string, string> | undefined;
    await expect(async () => {
      found = await run(FIND, kind, name);
      expect(found, `${kind} ${name}`).toBeTruthy();
    }).toPass({ timeout: 15_000 });
    return `${session}/element/${found?.[ELEMENT]}`;
  }
  const read = (): Promise<string> => run("return document.body.innerText");
  return {
    run,
    read,
    press: async (name: string) => ask("POST", `${await find("button", name)}/click`, {}),
    async fill(name: string, text: string) {
      const field = await find("input, textarea", name);
      await ask("POST", `${field}/clear`, {});
      await ask("POST", `${field}/value`, { text });
    },
    see: (text: string | RegExp) => expect.poll(read, { timeout: 15_000 }).toMatch(text),
    async shot(name: string) {
      mkdirSync(SHOTS, { recursive: true });
      const picture = await ask("GET", `${session}/screenshot`);
      writeFileSync(`${SHOTS}/${name}.png`, Buffer.from(picture, "base64"));
    },
    close: () => ask("DELETE", session),
  };
}

/** Types where the file goes into the question of the system. */
export function saveAs(path: string) {
  const type = (...command: string[]) => execFileSync("xdotool", command, { timeout: 15_000 });
  type("search", "--sync", "--name", "^Save", "windowfocus", "--sync");
  type("key", "ctrl+a");
  type("type", path);
  type("key", "Return");
}

/** What an assistant starts. */
export function startAssistant() {
  const server: ChildProcess = spawn(APP, ["mcp"], { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = new Map<number, (answer: Record<string, unknown>) => void>();
  if (server.stdout)
    createInterface(server.stdout).on("line", (line) => {
      const answer = JSON.parse(line);
      waiting.get(answer.id)?.(answer);
    });
  let count = 0;
  const send = (body: object) =>
    server.stdin?.write(`${JSON.stringify({ jsonrpc: "2.0", ...body })}\n`);
  // biome-ignore lint/suspicious/noExplicitAny: the shape depends on the method
  const request = (method: string, params: object): Promise<any> =>
    new Promise((resolve) => {
      const id = ++count;
      waiting.set(id, ({ result, error }) => resolve(result ?? error));
      send({ id, method, params });
    });
  return {
    async greet() {
      const clientInfo = { name: "test", version: "1" };
      const version = { protocolVersion: "2025-06-18", capabilities: {}, clientInfo };
      const greeting = await request("initialize", version);
      send({ method: "notifications/initialized" });
      return greeting;
    },
    tools: async () => (await request("tools/list", {})).tools,
    /** The text of the answer, and whether it is a refusal. */
    async call(name: string, args: object) {
      const { content, isError } = await request("tools/call", { name, arguments: args });
      return { text: content[0].text as string, isError: Boolean(isError) };
    },
    stop: () => server.kill(),
  };
}
