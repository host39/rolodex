import type {
  Changes,
  Contact,
  ContactData,
  Filters,
  ImportPreview,
  MergePlan,
  Overview,
  ProposalPreview,
} from "@web/types";

/** Fired when the local service no longer accepts the session. */
export const LOCKED = "rolodex:locked";
export const COMING_UP_DAYS = 90;

async function request<Result>(
  url: string,
  method = "GET",
  payload?: unknown,
  signal?: AbortSignal
): Promise<Result> {
  const response = await fetch(url, {
    method,
    signal,
    cache: "no-store",
    redirect: "error",
    headers: { "Content-Type": "application/json" },
    body: payload === undefined ? undefined : JSON.stringify(payload),
  });
  const result = await response.json().catch(() => null);
  if (!response.ok || result === null) {
    if (response.status === 401 && url !== "/api/session") window.dispatchEvent(new Event(LOCKED));
    throw Error(result?.error || "Cannot Reach the Local Rolodex Service");
  }
  return result;
}

const contactPath = (id: string) => `/api/contacts/${encodeURIComponent(id)}`;

export const photoUrl = (contact: Contact) =>
  `${contactPath(contact.id)}/photo?v=${contact.revision}`;

export const session = {
  read: () => request<{ unlocked: boolean }>("/api/session"),
  unlock: (code: string) => request<{ unlocked: boolean }>("/api/session", "POST", { code }),
  lock: () => request("/api/session", "DELETE"),
};

export const contacts = {
  overview: (signal?: AbortSignal) => request<Overview>("/api/overview", "GET", undefined, signal),
  async search(filters: Filters, signal?: AbortSignal, archived = false) {
    const query = new URLSearchParams({ archived: String(archived) });
    for (const [key, values] of Object.entries(filters))
      if (key === "q") query.set("q", values.join(" "));
      else for (const value of values) query.append(key, value);
    if (filters.upcoming) query.set("days", String(COMING_UP_DAYS));
    const url = `/api/contacts?${query}`;
    return (await request<{ records: Contact[] }>(url, "GET", undefined, signal)).records;
  },
  read: (id: string) => request<Contact>(contactPath(id)),
  create: (data: Changes) => request<Contact>("/api/contacts", "POST", { data }),
  update: ({ id, revision }: Contact, changes: Changes) =>
    request<Contact>(contactPath(id), "PATCH", { revision, changes }),
  remove: ({ id, revision }: Contact) =>
    request(contactPath(id), "DELETE", { revision, confirmed: true }),
};

export const duplicates = {
  plan: (primary: string, secondary: string) =>
    request<MergePlan>("/api/duplicates/plan", "POST", { primary, secondary }),
  merge: (primary: string, secondary: string, plan: MergePlan) =>
    request<Contact>("/api/duplicates/merge", "POST", {
      primary,
      secondary,
      primaryRevision: plan.primaryRevision,
      secondaryRevision: plan.secondaryRevision,
      confirmed: true,
    }),
};

export const transfer = {
  preview: (text: string) => request<ImportPreview>("/api/import/preview", "POST", { text }),
  apply: (text: string, digest: string) =>
    request<{ ids: string[] }>("/api/import/apply", "POST", { text, digest, confirmed: true }),
  exportAll: (selection: { ids?: string[]; archived?: true }) =>
    request<{ contacts: ContactData[] }>("/api/export", "POST", { ...selection, confirmed: true }),
};

export const proposals = {
  preview: (text: string) => request<ProposalPreview>("/api/proposals/preview", "POST", { text }),
  apply: (text: string) =>
    request<Contact>("/api/proposals/apply", "POST", { text, confirmed: true }),
};
