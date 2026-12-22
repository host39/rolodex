import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { _android, expect, type Page } from "@playwright/test";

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

/** Opens the app and returns its page. */
export async function open(): Promise<Page> {
  shell("am", "start", "-W", "-n", `${APP}/.MainActivity`);
  const [device] = await _android.devices();
  const view = await device.webView({ pkg: APP });
  return view.page();
}

/** The middle of something on the screen that is not a part of the page. */
async function find(what: string, matches: (node: string) => boolean) {
  let place: number[] = [];
  await expect(() => {
    const screen = adb("exec-out", "uiautomator", "dump", "/dev/tty").toString();
    const node = screen.match(/<node [^>]*>/g)?.find(matches);
    expect(node, what).toBeTruthy();
    place =
      node
        ?.match(/bounds="([^"]*)"/)?.[1]
        .match(/\d+/g)
        ?.map(Number) ?? [];
  }).toPass({ timeout: 60_000 });
  const [left, top, right, bottom] = place;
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

/** Saves what the app offers under the name that Android suggests. */
export async function saveDownload() {
  const [x, y] = await find("Save", (node) => /text="save"/i.test(node));
  shell("input", "tap", x, y);
}
