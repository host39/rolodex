import { inApp, send, server } from "@web/shell";
import type { Host } from "#wasm/rolodex.js";

const KEY_HEADER = "x-key-id";
const DATABASE = "rolodex";
const STORES = ["accounts", "records", "waiting", "files"];
/** Longest side of the small copy of a photo. */
const PREVIEW = 256;

interface StoredRecord {
  id: string;
  revision: number;
}

/** What Rolodex keeps in this browser. Every entry starts with the id of its account. */
function connect() {
  return new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => {
      for (const store of STORES) request.result.createObjectStore(store);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

let connection: Promise<IDBDatabase> | undefined;

/** Runs steps in one transaction, which stores all of them or none. */
async function transact<Result>(
  mode: IDBTransactionMode,
  steps: (store: (name: string) => IDBObjectStore) => IDBRequest<Result> | undefined
): Promise<Result | undefined> {
  connection ??= connect();
  const database = await connection.catch((reason) => {
    connection = undefined;
    throw reason;
  });
  return new Promise((resolve, reject) => {
    const transaction = database.transaction(STORES, mode);
    const last = steps((name) => transaction.objectStore(name));
    transaction.oncomplete = () => resolve(last?.result);
    transaction.onabort = () => reject(transaction.error ?? Error("Cannot Store in This Browser"));
  });
}

/** Not under the id of an account, because the server says which one that is. */
const keyOf = (what: "epoch" | "device", username: string) => `${what} ${server.get()} ${username}`;

const all = (user: string) => IDBKeyRange.bound([user], [user, []]);

/** Two tabs can bring revisions in any order, so an older one never replaces a newer one. */
function putRecord(records: IDBObjectStore, user: string, record: StoredRecord) {
  const key = [user, record.id];
  const read = records.get(key);
  read.onsuccess = () => {
    if (!read.result || read.result.revision < record.revision) records.put(record, key);
  };
}

/** A JPEG copy with nothing but the picture, or `undefined` for a photo that this browser cannot show. */
export async function shrink(mime: string, photo: Uint8Array, longest: number) {
  const picture = await createImageBitmap(new Blob([photo as BlobPart], { type: mime })).catch(
    () => undefined
  );
  if (!picture) return undefined;
  const scale = Math.min(1, longest / Math.max(picture.width, picture.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(picture.width * scale));
  canvas.height = Math.max(1, Math.round(picture.height * scale));
  const context = canvas.getContext("2d");
  if (!context) return undefined;
  // JPEG has no transparency.
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  picture.close();
  const small = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/jpeg", 0.8)
  );
  return small ? new Uint8Array(await small.arrayBuffer()) : undefined;
}

export const browser: Host = {
  server: () => server.get() ?? "",
  async send(method, path, token, kid, body) {
    if (inApp) return send(method, path, token, kid, body);
    const headers = new Headers();
    if (token) headers.set("Authorization", `Bearer ${token}`);
    if (kid) headers.set(KEY_HEADER, kid);
    else if (body.length) headers.set("Content-Type", "application/json");
    const answer = await fetch(path, {
      method,
      headers,
      body: body.length ? (body as BodyInit) : undefined,
      cache: "no-store",
      credentials: "omit",
      redirect: "error",
    });
    return {
      status: answer.status,
      kid: answer.headers.get(KEY_HEADER) ?? undefined,
      body: new Uint8Array(await answer.arrayBuffer()),
    };
  },
  loadMeta: (user) => transact("readonly", (store) => store("accounts").get(user)),
  loadEpoch: (username) =>
    transact("readonly", (store) => store("accounts").get(keyOf("epoch", username))),
  async saveEpoch(username, epoch) {
    const key = keyOf("epoch", username);
    await transact("readwrite", (store) => {
      if (epoch === undefined) store("accounts").delete(key);
      else store("accounts").put(epoch, key);
      return undefined;
    });
  },
  loadToken: (username) =>
    transact("readonly", (store) => store("accounts").get(keyOf("device", username))),
  async saveToken(username, token) {
    await transact("readwrite", (store) => store("accounts").put(token, keyOf("device", username)));
  },
  async loadRecords(user) {
    const records = await transact("readonly", (store) => store("records").getAll(all(user)));
    return JSON.stringify(records ?? []);
  },
  async save(user, meta, records, anew) {
    await transact("readwrite", (store) => {
      if (anew) store("records").delete(all(user));
      for (const record of JSON.parse(records)) putRecord(store("records"), user, record);
      store("accounts").put(meta, user);
      return undefined;
    });
  },
  async loadWaiting(user) {
    const writes = await transact("readonly", (store) => store("waiting").getAll(all(user)));
    return JSON.stringify(writes ?? []);
  },
  async saveWaiting(user, writes, settled) {
    await transact("readwrite", (store) => {
      for (const write of JSON.parse(writes)) store("waiting").put(write, [user, write.id]);
      for (const id of settled) store("waiting").delete([user, id]);
      return undefined;
    });
  },
  loadFile: (user, id) => transact("readonly", (store) => store("files").get([user, id])),
  async saveFile(user, id, kid, content) {
    await transact("readwrite", (store) => store("files").put({ kid, content }, [user, id]));
  },
  async removeFiles(user, ids) {
    await transact("readwrite", (store) => {
      for (const id of ids) store("files").delete([user, id]);
      return undefined;
    });
  },
  async forget(user) {
    await transact("readwrite", (store) => {
      store("accounts").delete(user);
      for (const name of ["records", "waiting", "files"]) store(name).delete(all(user));
      return undefined;
    });
  },
  shrink: (mime, photo) => shrink(mime, photo, PREVIEW),
};
