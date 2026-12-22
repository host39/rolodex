import { entry, entryKey } from "@web/format";
import type { Changes, ContactData, StoredFile, StoredLink } from "@web/types";

/** Custom fields the editor shows by name. The record keeps whatever spelling it already has. */
export const NAMED_FIELDS = ["Email", "City", "First Met", "Gift Ideas"] as const;
type NamedField = (typeof NAMED_FIELDS)[number];

export interface Pair {
  id: number;
  name: string;
  value: string;
}

export interface Draft {
  first: string;
  last: string;
  company: string;
  title: string;
  met: string;
  notes: string;
  numbers: string[];
  profiles: string[];
  likes: string;
  dislikes: string;
  named: Record<NamedField, string>;
  dates: Pair[];
  custom: Pair[];
  tags: string[];
  photos: StoredFile[];
  attachments: StoredFile[];
  relationships: StoredLink[];
  phoneSync: boolean;
}

let nextId = 0;
export const pair = (name = "", value = ""): Pair => ({ id: nextId++, name, value });

const pairs = (group: Record<string, string> = {}, skip: string[] = []) =>
  Object.entries(group)
    .filter(([name]) => !skip.includes(name))
    .map(([name, value]) => pair(name, value));

export function toDraft(data: Partial<ContactData>): Draft {
  const [first, ...last] = (data.name ?? "").split(" ");
  const named = Object.fromEntries(
    NAMED_FIELDS.map((name) => [name, entry(data.custom, name) ?? ""])
  ) as Draft["named"];
  const known = NAMED_FIELDS.flatMap((name) => entryKey(data.custom, name) ?? []);
  return {
    first,
    last: last.join(" "),
    company: data.employer ?? "",
    title: data.work ?? "",
    met: data.met ?? "",
    notes: data.notes ?? "",
    numbers: data.numbers?.length ? data.numbers : [""],
    profiles: data.profiles ?? [],
    likes: data.likes?.join("\n") ?? "",
    dislikes: data.dislikes?.join("\n") ?? "",
    named,
    dates: pairs(data.dates),
    custom: pairs(data.custom, known),
    tags: data.tags ?? [],
    photos: data.photos ?? [],
    attachments: data.attachments ?? [],
    relationships: data.relationships ?? [],
    phoneSync: data.phone_sync ?? false,
  };
}

const clean = (items: string[]) => items.map((item) => item.trim()).filter(Boolean);

function group(items: Pair[], what: string) {
  const filled = items.filter(({ name, value }) => name.trim() || value.trim());
  const names = filled.map(({ name }) => name.trim());
  if (filled.some(({ name, value }) => !name.trim() || !value.trim()))
    throw Error(`Give Every ${what} a Name and a Value`);
  if (new Set(names).size !== names.length) throw Error(`Use Each ${what} Name Once`);
  return Object.fromEntries(filled.map(({ name, value }) => [name.trim(), value.trim()]));
}

function build(draft: Draft, original: Partial<ContactData>): Changes {
  const custom = group(draft.custom, "Custom Field");
  for (const name of NAMED_FIELDS) {
    const value = draft.named[name].trim();
    if (!value) continue;
    if (entryKey(custom, name)) throw Error("Use Each Custom Field Name Once");
    custom[entryKey(original.custom, name) ?? name] = value;
  }
  return {
    name: clean([draft.first, draft.last]).join(" "),
    work: draft.title.trim(),
    employer: draft.company.trim(),
    met: draft.met.trim(),
    notes: draft.notes.trim() ? draft.notes : "",
    numbers: clean(draft.numbers),
    profiles: clean(draft.profiles),
    likes: clean(draft.likes.split("\n")),
    dislikes: clean(draft.dislikes.split("\n")),
    dates: group(draft.dates, "Date"),
    custom,
    tags: draft.tags,
    photos: draft.photos,
    attachments: draft.attachments,
    relationships: draft.relationships,
    phone_sync: draft.phoneSync,
  };
}

const sorted = (value: unknown) =>
  value && typeof value === "object" && !Array.isArray(value)
    ? Object.entries(value).sort(([a], [b]) => a.localeCompare(b))
    : value;
const same = (a: unknown, b: unknown) => JSON.stringify(sorted(a)) === JSON.stringify(sorted(b));

/** Only what the person changed, so a save never rewrites a field they did not touch. */
export function changesOf(draft: Draft, original: Partial<ContactData>): Changes {
  const before = build(toDraft(original), original);
  const after = build(draft, original);
  const changed = Object.entries(after).filter(
    ([key, value]) => !same(value, before[key as keyof ContactData])
  );
  return Object.fromEntries(
    changed.map(([key, value]) => {
      const empty = !value || (typeof value === "object" && !Object.keys(value).length);
      return [key, empty && typeof value !== "boolean" && key !== "name" ? null : value];
    })
  );
}
