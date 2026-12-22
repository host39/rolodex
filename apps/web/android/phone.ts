import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { _android, type AndroidDevice, expect, type Page } from "@playwright/test";

const APP = "com.host39.rolodex";
const PIN = "2580";
const SHOTS = process.env.ROLODEX_SCREENSHOTS ?? "test-results/android";

/** Everything outside of the page goes through `adb`. */
const adb = (...command: string[]) => execFileSync("adb", command, { timeout: 120_000 });
export const shell = (...command: string[]) => adb("shell", ...command).toString();

export const back = () => shell("input", "keyevent", "KEYCODE_BACK");

/** Without it the app has no way to the server of the test. */
export const connect = (port: string) => adb("reverse", `tcp:${port}`, `tcp:${port}`);
export const disconnect = () => adb("reverse", "--remove-all");

export function shot(name: string) {
  mkdirSync(SHOTS, { recursive: true });
  // The screen shows a page a moment after the page is ready.
  shell("sleep", "1");
  writeFileSync(`${SHOTS}/${name}.png`, adb("exec-out", "screencap", "-p"));
}

/** Installs the app on an emulator that has a screen lock, and returns how to undo it. */
export function install() {
  shell("settings", "put", "global", "window_animation_scale", "0");
  shell("locksettings", "set-pin", PIN);
  adb("install", "-r", process.env.ROLODEX_APK ?? "");
  return () => {
    adb("uninstall", APP);
    shell("locksettings", "clear", "--old", PIN);
  };
}

export const stop = () => shell("am", "force-stop", APP);

let device: AndroidDevice | undefined;

/** Opens the app and returns its page. */
export async function open(): Promise<Page> {
  // Playwright remembers the page of an app that was stopped, and would return that one.
  await device?.close();
  shell("am", "start", "-W", "-n", `${APP}/.MainActivity`);
  [device] = await _android.devices();
  const view = await device.webView({ pkg: APP });
  return view.page();
}

/** The middle of something on the screen that is not a part of the page, once it stands still. */
async function find(what: string, matches: (node: string) => boolean) {
  let bounds = "";
  await expect(() => {
    const screen = adb("exec-out", "uiautomator", "dump", "/dev/tty").toString();
    const before = bounds;
    const node = screen.match(/<node [^>]*>/g)?.find(matches);
    bounds = node?.match(/bounds="([^"]*)"/)?.[1] ?? "";
    expect(bounds, what).toBeTruthy();
    expect(bounds, what).toBe(before);
  }).toPass({ timeout: 60_000 });
  const [left, top, right, bottom] = (bounds.match(/\d+/g) ?? []).map(Number);
  return [(left + right) / 2, (top + bottom) / 2].map((at) => String(Math.round(at)));
}

/** Android's own question, which is not a part of the app. */
const seePinPrompt = () =>
  find("PIN prompt", (node) => node.includes('password="true"') && !node.includes(APP));

export async function enterPin() {
  await seePinPrompt();
  shell("input", "text", PIN);
  shell("input", "keyevent", "KEYCODE_ENTER");
}

export async function refusePin() {
  await seePinPrompt();
  // The first one closes the keyboard.
  back();
  if (/mCurrentFocus=.*(Biometric|ConfirmDevice|Credential)/.test(shell("dumpsys", "window")))
    back();
}

/** Taps something outside of the page, by its text. */
export async function tap(text: RegExp) {
  const [x, y] = await find(String(text), (node) => text.test(node));
  shell("input", "tap", x, y);
}

const query = (path: string, columns: string) =>
  shell(
    "content",
    "query",
    "--uri",
    `content://com.android.contacts/${path}`,
    "--projection",
    columns
  );

/** The name that the phone shows for a call. */
export const whoCalls = (number: string) => query(`phone_lookup/${number}`, "display_name");
/** Everything among the phone's own contacts. */
export const readPhonebook = () => query("data", "mimetype:data1:data2:data3");

/** Saves what the app offers under the name that Android suggests. */
export async function saveDownload() {
  await tap(/text="save"/i);
}
