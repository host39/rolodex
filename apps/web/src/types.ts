/** A photo or an attached file. Its content is stored on its own. */
export interface StoredFile {
  id: string;
  name: string;
  mime: string;
  size: number;
  /** The small copy of a photo. */
  preview?: string;
}

export interface Welcome {
  needsSetup: boolean;
  registration: "off" | "pending" | "open";
}

/** What the phone's own contacts get of a person. */
export interface CallerName {
  name: string;
  numbers: string[];
  photo?: StoredFile;
}

/** Fields that this and another device changed. A side is missing where it was deleted. */
export interface Conflict {
  id: string;
  name: string;
  mine?: Changes | ViewChanges | null;
  theirs?: Changes | ViewChanges | null;
}

/** Changes that the server does not have yet, those with a conflict included. */
export interface Unsent {
  count: number;
  conflicts: Conflict[];
}

/** What this device can do with the contacts. A `new` account has no key yet. */
export type Access = "new" | "locked" | "unlocked";

export type WayKind = "password" | "passphrase" | "security_key" | "recovery_key";

/** A way to unlock the contacts. */
export interface Way {
  id: string;
  kind: WayKind;
  label: string;
  stale: boolean;
}

export interface SignedInDevice {
  id: string;
  current: boolean;
  lastUsedAt: string;
  userAgent: string;
}

export interface Person {
  id: string;
  username: string;
  role: string;
  pending: boolean;
}

export type Selection = "all" | "archived" | { ids: string[] };

/** `id` points at another record; `name` is a person without a record of their own. */
export type StoredLink = { type: string; id: string } | { type: string; name: string };

export interface ContactData {
  name: string;
  work?: string;
  employer?: string;
  met?: string;
  notes?: string;
  phone_sync?: boolean;
  starred?: boolean;
  archived?: boolean;
  archived_on?: string;
  dates?: Record<string, string>;
  custom?: Record<string, string>;
  numbers?: string[];
  profiles?: string[];
  likes?: string[];
  dislikes?: string[];
  tags?: string[];
  relationships?: StoredLink[];
  photos?: StoredFile[];
  attachments?: StoredFile[];
}

/** `null` removes an optional field. */
export type Changes = { [Key in keyof ContactData]?: ContactData[Key] | null };

export interface Birthday {
  id: string;
  name: string;
  date: string;
}

export interface ComingUp {
  label: string;
  date: string;
  years: number;
}

export interface Contact {
  id: string;
  revision: number;
  /** Times such as `2025-12-31T23:59:59Z`. */
  added: string;
  edited: string;
  data: ContactData;
  /** The file with its picture. */
  photo?: string;
  upcoming?: ComingUp[];
  /** The server does not have the latest change yet. */
  isWaiting?: boolean;
}

/**
 * A relationship seen from one contact. `type` is what the other person is to them, `label` what
 * they are to the other person. `owner`, `revision` and `index` say which record stores the link.
 */
export interface Link {
  type: string;
  name: string;
  label: string;
  owner: string;
  revision: number;
  index: number;
  id?: string;
}

export interface Duplicate {
  left: string;
  right: string;
  reasons: string[];
}

/** Something that is probably a mistake. Without `changes` only the person can put it right. */
export interface Fix {
  id: string;
  problem: string;
  found: string;
  changes?: Changes;
}

export interface Facet {
  value: string;
  count: number;
}

export type FacetKey = "met" | "tag" | "relationship" | "employer" | "city" | "hasCustom";

export type FilterKey =
  | FacetKey
  | "starred"
  | "upcoming"
  | "hasBirthday"
  | "birthdayMonth"
  | "lastEdited"
  | "phone_sync"
  | "hasPhoto"
  | "q";

export type Filters = { [Key in FilterKey]?: string[] };

/** Filters that the person saved under a name. */
export interface SavedView {
  id: string;
  name: string;
  filters: Filters;
}
export type ViewChanges = Partial<Omit<SavedView, "id">>;

export interface Overview {
  records: Contact[];
  links: Record<string, Link[]>;
  facets: Record<FacetKey, Facet[]>;
  duplicates: Duplicate[];
  fixes: Fix[];
  views: SavedView[];
  relationshipPairs: [string, string][];
}

export interface MergePlan {
  changes: Changes;
  conflicts: string[];
  primaryRevision: number;
  secondaryRevision: number;
}

export interface ImportPreview {
  format: string;
  count: number;
  names: string[];
  warnings: string[];
}

export interface ProposalPreview {
  id: string;
  name: string;
  current: Changes;
  changes: Changes;
}
