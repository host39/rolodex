import { Channel, invoke } from "@tauri-apps/api/core";
import { proposals } from "@web/api";
import { inApp, onAndroid } from "@web/shell";
import { message } from "@web/vault";

/** What can be shared, by the names of the contact. The rules refuse everything else. */
export const SHAREABLE = {
  name: "Name",
  numbers: "Phone Numbers",
  work: "Work",
  employer: "Employer",
  met: "Where Met",
  dates: "Dates",
  likes: "Likes",
  dislikes: "Dislikes",
  tags: "Labels",
  profiles: "Profiles",
  custom: "Custom Fields",
};

export interface Shared {
  contacts: string[];
  fields: string[];
}

/** Random ids and names of fields, so nothing readable about anybody. */
const SHARED = "rolodex.assistant";

/** Whether this device has a door for an assistant. */
export const hasAssistant = inApp && !onAndroid;

export const assistant = {
  shared: (): Shared =>
    JSON.parse(localStorage.getItem(SHARED) ?? "null") ?? { contacts: [], fields: [] },
  share: (shared: Shared) => localStorage.setItem(SHARED, JSON.stringify(shared)),
  clear: () => localStorage.removeItem(SHARED),
};

async function answer(question: string) {
  const shared = assistant.shared();
  if (!shared.contacts.length || !shared.fields.length)
    return { refused: "Nothing Is Shared. Choose Contacts and Fields in Settings > Assistant." };
  try {
    return { found: await proposals.answer(shared, question) };
  } catch (reason) {
    return { refused: message(reason) };
  }
}

if (hasAssistant) {
  const questions = new Channel<{ number: number; question: string }>();
  questions.onmessage = async ({ number, question }) =>
    invoke("plugin:assistant|answer", { number, answer: await answer(question) });
  invoke("plugin:assistant|listen", { questions });
}
