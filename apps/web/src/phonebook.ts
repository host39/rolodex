import { contacts, files } from "@web/api";
import { shrink } from "@web/device";
import { ask, onAndroid, toBase64 } from "@web/shell";
import type { CallerName } from "@web/types";

/** Longest side of the photo that Android shows for a call. */
const PHOTO = 720;
const REFUSED = "rolodex.phonebook";

export type PhonebookState = "allowed" | "refused" | "unasked";

/** What an entry was written from. The photo is left out while it cannot be loaded. */
const sourceOf = ({ name, numbers, photo }: CallerName, hasPhoto: boolean) =>
  JSON.stringify([name, numbers, hasPhoto ? photo?.id : undefined]);

/** A new file without what the camera wrote into the old one. */
async function readPhoto({ photo }: CallerName) {
  if (!photo) return undefined;
  const content = await files.read(photo.id).catch(() => undefined);
  return content && shrink(photo.mime, content, PHOTO);
}

async function write(names: Record<string, CallerName>) {
  const { entries } = await ask<{ entries: Record<string, string> }>("names");
  for (const id of Object.keys(entries)) if (!names[id]) await ask("unname", { id });
  for (const [id, caller] of Object.entries(names)) {
    if (entries[id] === sourceOf(caller, true)) continue;
    const photo = await readPhoto(caller);
    const source = sourceOf(caller, Boolean(photo));
    if (entries[id] === source) continue;
    const { name, numbers } = caller;
    await ask("name", { id, source, name, numbers, photo: photo && toBase64(photo) });
  }
}

let running = Promise.resolve();

/** The people with Phone Sync on, among the phone's own contacts. */
export const phonebook = {
  async state(): Promise<PhonebookState> {
    const { allowed } = await ask<{ allowed: boolean }>("allowed");
    if (allowed) return "allowed";
    return localStorage.getItem(REFUSED) ? "refused" : "unasked";
  },
  /** Asks for access to the contacts of the phone. */
  async allow() {
    const { allowed } = await ask<{ allowed: boolean }>("allow");
    if (allowed) localStorage.removeItem(REFUSED);
    else localStorage.setItem(REFUSED, "yes");
    return allowed;
  },
  /** Brings the entries up to date, one run after the other. It asks once, for the first person. */
  update() {
    if (!onAndroid) return;
    running = running
      .then(async () => {
        const names = await contacts.callerNames();
        const state = await phonebook.state();
        const isNeeded = Object.keys(names).length > 0;
        if (state === "allowed" || (state === "unasked" && isNeeded && (await phonebook.allow())))
          await write(names);
      })
      // The next change tries again.
      .catch(() => {});
  },
  /** Removes every entry, after a run that still writes. */
  async clear() {
    if (!onAndroid) return;
    running = running.then(() => ask("clear")).catch(() => {});
    await running;
  },
};
