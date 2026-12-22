import { invoke, isTauri } from "@tauri-apps/api/core";

/** The page runs in an installed app instead of a browser. */
export const inApp = isTauri();
export const onAndroid = inApp && navigator.userAgent.includes("Android");

const SERVER = "rolodex.server";
/** `on` while the secret store opens the app, `off` when the person does not want that. */
const KEEPING = "rolodex.keeping";

export const ask = <Answer = void>(command: string, details?: Record<string, unknown>) =>
  invoke<Answer>(`plugin:shell|${command}`, details);

export function toBase64(content: Uint8Array) {
  let text = "";
  // More at once would not fit into the arguments of a call.
  for (let start = 0; start < content.length; start += 0x8000)
    text += String.fromCharCode(...content.subarray(start, start + 0x8000));
  return btoa(text);
}

/** The server that an app talks to. A browser talks to the one that the page came from. */
export const server = {
  get: () => (inApp ? localStorage.getItem(SERVER) : window.location.origin),
  set(address: string) {
    const typed = address.trim();
    const { origin, protocol } = new URL(typed.includes("://") ? typed : `https://${typed}`);
    if (!/^https?:$/.test(protocol)) throw Error("Enter an Address That Starts With https://");
    localStorage.setItem(SERVER, origin);
  },
  clear: () => localStorage.removeItem(SERVER),
};

/** Like `fetch`, for a page whose policy allows no other origin. */
export async function send(
  method: string,
  path: string,
  token: string | undefined,
  kid: string | undefined,
  body: Uint8Array
) {
  const details = { server: server.get(), method, path, token, kid, body: toBase64(body) };
  const packed = new Uint8Array(await ask<ArrayBuffer>("send", details));
  const end = 3 + packed[2];
  return {
    status: packed[0] * 256 + packed[1],
    kid: new TextDecoder().decode(packed.subarray(3, end)) || undefined,
    body: packed.slice(end),
  };
}

let kept: string | undefined;

/** One secret in the secret store of the system: the session and the keys. */
export const secretStore = {
  isUsed: () => inApp && localStorage.getItem(KEEPING) === "on",
  isWanted: () => inApp && localStorage.getItem(KEEPING) !== "off",
  /** Answers false when the system or the person refuses. */
  async keep(secret: string) {
    if (secret === kept) return true;
    const answer = await ask<{ kept: boolean }>("keep", { secret });
    kept = answer.kept ? secret : undefined;
    localStorage.setItem(KEEPING, answer.kept ? "on" : "off");
    return answer.kept;
  },
  /** Nothing when it is gone, and `refused` when the person did not approve. */
  async recall() {
    const answer = await ask<{ secret?: string; refused?: boolean }>("recall");
    kept = answer.secret;
    if (!answer.secret && !answer.refused) localStorage.removeItem(KEEPING);
    return answer;
  },
  /** `off` also stops asking until the person turns it on again. */
  async forget(off = false) {
    if (!inApp) return;
    kept = undefined;
    if (off) localStorage.setItem(KEEPING, "off");
    else if (secretStore.isUsed()) localStorage.removeItem(KEEPING);
    await ask("forget");
  },
};

/** Hands a file to the person, readable by everyone who gets it. */
export async function saveFile(name: string, content: Uint8Array | string) {
  if (inApp) {
    const bytes = typeof content === "string" ? new TextEncoder().encode(content) : content;
    return ask("save", { name, content: toBase64(bytes) });
  }
  // Never the stored type, so that no browser opens a page that hides in a file.
  const blob = new Blob([content as BlobPart], { type: "application/octet-stream" });
  const href = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = href;
  anchor.download = name;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(href), 5000);
}

/** Gives the bars of the phone the background of the page under them. */
export function paintBars() {
  if (!onAndroid) return;
  const page = document.querySelector(".unlock") ?? document.documentElement;
  const [red, green, blue] =
    getComputedStyle(page).backgroundColor.match(/\d+/g)?.map(Number) ?? [];
  const color = `#${[red, green, blue].map((part) => part.toString(16).padStart(2, "0")).join("")}`;
  ask("paint", { color, dark: red + green + blue < 384 });
}

// A link leaves the app for the browser, the dialer or the mail program.
if (inApp)
  document.addEventListener("click", (event) => {
    const link = (event.target as Element).closest?.("a[href]");
    if (!(link instanceof HTMLAnchorElement) || link.origin === window.location.origin) return;
    event.preventDefault();
    ask("visit", { address: link.href });
  });
