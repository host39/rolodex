export interface Media {
  name: string;
  mime: string;
  data: string;
}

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
  photos?: Media[];
  attachments?: Media[];
}

/** `null` removes an optional field. */
export type Changes = { [Key in keyof ContactData]?: ContactData[Key] | null };

export interface ComingUp {
  label: string;
  date: string;
  years: number;
}

export interface Contact {
  id: string;
  revision: number;
  data: ContactData;
  hasPhoto?: boolean;
  upcoming?: ComingUp[];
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

export interface Facet {
  value: string;
  count: number;
}

export type FacetKey = "met" | "tag" | "relationship" | "employer" | "city" | "hasCustom";

export type FilterKey =
  FacetKey | "starred" | "upcoming" | "birthdayMonth" | "phone_sync" | "hasPhoto" | "q";

export type Filters = { [Key in FilterKey]?: string[] };

export interface Overview {
  records: Contact[];
  links: Record<string, Link[]>;
  facets: Record<FacetKey, Facet[]>;
  duplicates: Duplicate[];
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
  digest: string;
  warnings: string[];
}

export interface ProposalPreview {
  id: string;
  name: string;
  current: Changes;
  changes: Changes;
}
