import type { Shared } from "@web/assistant";
import { browser } from "@web/device";
import { today } from "@web/format";
import { createCredential, readCredential } from "@web/securityKeys";
import { inApp, secretStore } from "@web/shell";
import type {
  Access,
  Birthday,
  CallerName,
  Changes,
  Contact,
  Filters,
  ImportPreview,
  MergePlan,
  Overview,
  Person,
  ProposalPreview,
  Selection,
  SignedInDevice,
  StoredFile,
  Unsent,
  Way,
  WayKind,
  Welcome,
} from "@web/types";
import load, { createRecoveryKey, Rolodex, SecurityKey } from "#wasm/rolodex.js";

/** Fired when the contacts have to be unlocked again. */
export const LOCKED = "rolodex:locked";
/** Fired when the server no longer accepts the session. */
export const SIGNED_OUT = "rolodex:signed-out";
/** Fired when the server says something about the key that cannot be true. `detail` says what. */
export const UNTRUSTED = "rolodex:untrusted";
/** Fired when another device changed contacts. */
export const CHANGED = "rolodex:changed";
export const COMING_UP_DAYS = 90;

const SESSION = "rolodex.session";

const started = load().then(() => {
  const client = new Rolodex(browser);
  const session = sessionStorage.getItem(SESSION);
  if (session) client.resume(session);
  return client;
});

/** The code of a failure. The texts are for people. */
export const codeOf = (reason: unknown) => (reason instanceof Error ? reason.name : "");

async function run<Result>(step: (client: Rolodex) => Result | Promise<Result>): Promise<Result> {
  const client = await started;
  try {
    return await step(client);
  } catch (reason) {
    const code = codeOf(reason);
    if (code === "LOCKED") window.dispatchEvent(new Event(LOCKED));
    if (code === "SIGNED_OUT") window.dispatchEvent(new Event(SIGNED_OUT));
    if (code === "UNTRUSTED")
      window.dispatchEvent(new CustomEvent(UNTRUSTED, { detail: (reason as Error).message }));
    throw reason;
  } finally {
    // A reload keeps this tab signed in. The key is never stored. An app has its secret store.
    const session = client.session();
    if (session && !inApp) sessionStorage.setItem(SESSION, session);
  }
}

async function read<Result>(step: (client: Rolodex) => string | Promise<string>): Promise<Result> {
  return JSON.parse(await run(step));
}

/** Lets the app open again without a password. It asks again only after something changed. */
async function keepUnlocked(wanted = secretStore.isWanted()) {
  if (!wanted) return;
  const client = await started;
  const secret = JSON.stringify({ session: client.session(), keys: client.exportKeys() });
  await secretStore.keep(secret);
}

const site = () => window.location.hostname;

export const account = {
  greet: () => read<Welcome>((client) => client.greet()),
  signIn: (username: string, password: string) =>
    run((client) => client.signIn(username, password)),
  /** Believes the server about the key of an account, although this device saw a newer one. */
  trustAgain: (username: string) => run((client) => client.forgetEpoch(username)),
  signUp: (username: string, password: string, setupToken?: string) =>
    run((client) => client.signUp(username, password, setupToken)),
  enroll: (enrollment: string, password: string) =>
    run((client) => client.enroll(enrollment, password)),
  async changePassword(current: string, next: string) {
    await run((client) => client.changePassword(current, next));
    await keepUnlocked();
  },
  isSignedIn: () => run((client) => Boolean(client.session())),
  /** Forgets the session without the server, which ended it already. */
  async forgetSession() {
    sessionStorage.removeItem(SESSION);
    await secretStore.forget();
  },
  whoAmI: () =>
    read<{ username: string; isAdministrator: boolean }>((client) => client.session() ?? "{}"),
  /** Ends the session on the server. `forgetSession` clears what this device kept. */
  async signOut() {
    photos.clear();
    await run((client) => client.signOut());
  },
  devices: () => read<SignedInDevice[]>((client) => client.devices()),
  endDevice: (id: string) => run((client) => client.endDevice(id)),
};

export const people = {
  list: () => read<Person[]>((client) => client.people()),
  invite: (username: string) => run((client) => client.invite(username)),
  resetPassword: (id: string) => run((client) => client.resetPassword(id)),
  approve: (id: string) => run((client) => client.approvePerson(id)),
  remove: (id: string) => run((client) => client.deletePerson(id)),
};

export const keys = {
  open: () => read<Access>((client) => client.open()),
  createRecoveryKey: () => run(createRecoveryKey),
  create: (recoveryKey: string, withPassword: boolean, password?: string) =>
    run((client) => client.createKey(recoveryKey, withPassword, password)),
  unlock: (kind: WayKind, secret: string) =>
    run((client) => client.unlock(JSON.stringify({ kind, secret }))),
  unlockWithSecurityKey: () =>
    run(async (client) => {
      const secret = await readCredential(client.askSecurityKey(site()));
      await client.unlock(JSON.stringify({ kind: "security_key", secret }));
    }),
  keepUnlocked,
  /**
   * Opens with what the secret store kept. `refused` when the person did not approve, and
   * `signed-out` when nothing is left.
   */
  async recall(): Promise<Access | "refused" | "signed-out"> {
    const { secret, refused } = await secretStore.recall();
    if (!secret) return refused ? "refused" : "signed-out";
    const { session, keys } = JSON.parse(secret);
    return read((client) => {
      client.resume(session);
      return client.unlockWithKeys(keys);
    });
  },
  lock() {
    photos.clear();
    return run((client) => client.lock());
  },
  ways: () => read<Way[]>((client) => client.ways()),
  addPassphrase: (passphrase: string) => run((client) => client.addPassphrase(passphrase)),
  addRecoveryKey: (recoveryKey: string) => run((client) => client.addRecoveryKey(recoveryKey)),
  addPassword: (password: string) => run((client) => client.addPassword(password)),
  addSecurityKey: (label: string) =>
    run(async (client) => {
      const key = new SecurityKey(site());
      try {
        const question = key.readCreated(
          JSON.stringify(await createCredential(client.askToCreate(key)))
        );
        if (question) key.readAnswer(JSON.stringify(await readCredential(question)));
        await client.addSecurityKey(key, label);
      } finally {
        key.free();
      }
    }),
  removeWay: (id: string) => run((client) => client.removeWay(id)),
  async replace(password: string, recoveryKey: string) {
    await run((client) => client.replaceKey(password, recoveryKey));
    await keepUnlocked();
  },
  /** Reads what other devices changed. */
  async sync() {
    if (await run((client) => client.sync())) window.dispatchEvent(new Event(CHANGED));
  },
  async unsent() {
    const unsent = await read<Unsent>((client) => client.unsent());
    for (const side of unsent.conflicts.flatMap(({ mine, theirs }) => [mine, theirs]))
      if (side && "filters" in side && side.filters) side.filters = fromFilters(side.filters);
    return unsent;
  },
  settle: (id: string, keepMine: boolean) => run((client) => client.settle(id, keepMine)),
  countUnreadable: () => run((client) => client.countUnreadable()),
};

function toFilters({ q = [], birthdayMonth, lastEdited, ...filters }: Filters, archived: boolean) {
  const flags = ["starred", "phone_sync", "hasPhoto", "hasBirthday", "upcoming"] as const;
  return {
    ...filters,
    ...Object.fromEntries(
      flags.flatMap((flag) => (filters[flag] ? [[flag, filters[flag][0] === "true"]] : []))
    ),
    birthdayMonth: birthdayMonth && Number(birthdayMonth[0]),
    lastEdited: lastEdited?.[0],
    q: q.join(" "),
    archived,
  };
}

/** The other way round. */
const fromFilters = (filters: object): Filters =>
  Object.fromEntries(
    Object.entries(filters).flatMap(([key, value]) => {
      if (key === "archived" || value === null || !String(value)) return [];
      return [[key, Array.isArray(value) ? value : [String(value)]]];
    })
  );

export const contacts = {
  callerNames: () => read<Record<string, CallerName>>((client) => client.callerNames()),
  async overview() {
    const overview = await read<Overview>((client) => client.overview(today()));
    for (const view of overview.views) view.filters = fromFilters(view.filters);
    return overview;
  },
  search: (filters: Filters, archived = false) =>
    read<Contact[]>((client) =>
      client.search(JSON.stringify(toFilters(filters, archived)), today(), COMING_UP_DAYS)
    ),
  /** Whose birthday is at most `days` away. */
  birthdays: (days: number) => read<Birthday[]>((client) => client.birthdays(today(), days)),
  read: (id: string) => read<Contact>((client) => client.read(id)),
  create: (data: Changes) => read<Contact>((client) => client.create(JSON.stringify(data))),
  update: ({ id, revision }: Contact, changes: Changes) =>
    read<Contact>((client) => client.update(id, revision, JSON.stringify(changes), today())),
  remove: ({ id, revision }: Contact) => run((client) => client.remove(id, revision)),
};

export const views = {
  /** Takes the place of a view with the same name or filters. */
  async save(name: string, filters: Filters) {
    const view = JSON.stringify({ name, filters: toFilters(filters, false) });
    await run((client) => client.saveView(view));
    window.dispatchEvent(new Event(CHANGED));
  },
  async remove(id: string) {
    await run((client) => client.deleteView(id));
    window.dispatchEvent(new Event(CHANGED));
  },
};

export const duplicates = {
  plan: (primary: string, secondary: string) =>
    read<MergePlan>((client) => client.reviewMerge(primary, secondary)),
  merge: (primary: string, secondary: string, plan: MergePlan) =>
    read<Contact>((client) =>
      client.merge(primary, plan.primaryRevision, secondary, plan.secondaryRevision, today())
    ),
};

export const transfer = {
  preview: (text: string) => read<ImportPreview>((client) => client.previewImport(text)),
  /** Imports what was previewed last. */
  apply: () => run((client) => client.applyImport()),
  /** The text of a file that everyone can read. */
  export: (selection: Selection) =>
    run((client) => client.exportContacts(JSON.stringify(selection))),
};

export const proposals = {
  /** Answers an assistant. The rules leave out what is not shared. */
  answer: (shared: Shared, question: string) =>
    read<unknown>((client) => client.answerAssistant(JSON.stringify(shared), question, today())),
  preview: (text: string) =>
    read<ProposalPreview>((client) => client.reviewProposal(text, today())),
  apply: (text: string) => read<Contact>((client) => client.applyProposal(text, today())),
};

const bytesOf = async (file: File) => new Uint8Array(await file.arrayBuffer());

export const files = {
  savePhoto: async (file: File): Promise<StoredFile> => {
    const content = await bytesOf(file);
    return read((client) => client.savePhoto(file.name, file.type, content));
  },
  saveAttachment: async (file: File): Promise<StoredFile> => {
    const content = await bytesOf(file);
    const mime = file.type || "application/octet-stream";
    return read((client) => client.saveAttachment(file.name, mime, content));
  },
  read: (id: string) => run((client) => client.readFile(id)),
};

const links = new Map<string, Promise<string>>();

/** Opened photos of this page. They go when it locks. */
export const photos = {
  link(id: string) {
    let link = links.get(id);
    if (!link) {
      link = files.read(id).then((content) => {
        const url = URL.createObjectURL(new Blob([content as BlobPart]));
        // Locked meanwhile.
        if (links.get(id) !== link) URL.revokeObjectURL(url);
        return url;
      });
      link.catch(() => links.delete(id));
      links.set(id, link);
    }
    return link;
  },
  clear() {
    for (const link of links.values()) link.then(URL.revokeObjectURL).catch(() => {});
    links.clear();
  },
};
