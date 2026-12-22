import type { Changes, ContactData, FilterKey, Filters } from "@web/types";

export const FILTER_LABELS: Record<FilterKey, string> = {
  starred: "Starred",
  upcoming: "Coming Up",
  tag: "Label",
  met: "Where Met",
  relationship: "Relationship",
  employer: "Company",
  city: "City",
  birthdayMonth: "Birthday In",
  phone_sync: "Phone Sync",
  hasPhoto: "Photo",
  hasCustom: "Custom Field",
  q: "Search",
};

const FIELD_LABELS: Record<keyof ContactData, string> = {
  name: "Name",
  work: "Job Title",
  employer: "Company",
  met: "Where Met",
  notes: "Notes",
  phone_sync: "Phone Sync",
  starred: "Starred",
  archived: "Archived",
  archived_on: "Archived On",
  dates: "Dates",
  custom: "Custom Fields",
  numbers: "Phone",
  profiles: "Profile Links",
  likes: "Likes",
  dislikes: "Dislikes",
  tags: "Labels",
  relationships: "Relationships",
  photos: "Photos",
  attachments: "Files",
};

const label = (key: string) => FIELD_LABELS[key as keyof ContactData] ?? key;

/** Names a field such as `work` or, inside a group, `custom.Email`. */
export function fieldLabel(path: string) {
  const [key, ...rest] = path.split(".");
  return rest.length ? rest.join(".") : label(key);
}

export function fieldText(value: Changes[keyof ContactData]): string {
  if (value === null || value === undefined) return "Nothing Yet";
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "string") return value;
  if (Array.isArray(value))
    return value
      .map((item) => {
        if (typeof item === "string") return item;
        return "name" in item ? item.name : item.type;
      })
      .join(", ");
  return Object.entries(value)
    .map(([key, text]) => `${key}: ${text}`)
    .join(", ");
}

/** The day where the person is, as `2025-12-31`. */
export const today = () => new Date().toLocaleDateString("sv");

export const monthName = (month: number) =>
  new Date(2000, month - 1, 1).toLocaleDateString("en-GB", { month: "long" });

const day = (iso: string) => new Date(`${iso}T00:00:00`);
export const shortDate = (iso: string) =>
  day(iso).toLocaleDateString("en-GB", { day: "numeric", month: "short" });
export const longDate = (iso: string) =>
  day(iso).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });
export const monthOf = (iso: string) =>
  day(iso).toLocaleDateString("en-GB", { month: "short", year: "numeric" });

export const plural = (count: number, noun: string) =>
  `${count.toLocaleString("en")} ${noun}${count === 1 ? "" : "s"}`;

export const firstName = (data: ContactData) => data.name.split(" ")[0];

export const possessive = (name: string) => `${name}’s`;

/** Records made outside the app can spell a field name in any case. */
export function entryKey(group: Record<string, string> | undefined, name: string) {
  return Object.keys(group ?? {}).find((key) => key.trim().toLowerCase() === name.toLowerCase());
}

export function entry(group: Record<string, string> | undefined, name: string) {
  const key = entryKey(group, name);
  return key === undefined ? undefined : group?.[key];
}

export const job = (data: ContactData, separator = ", ") =>
  [data.work, data.employer].filter(Boolean).join(separator);

export function filterText(key: FilterKey, values: string[]) {
  if (key === "birthdayMonth") return values.map((value) => monthName(Number(value))).join(", ");
  return values
    .map((value) => (value === "true" ? "Yes" : value === "false" ? "No" : value))
    .join(", ");
}

/** The heading over filtered results, such as "Work, Met at Orbit Labs". */
export function filterHeading(filters: Filters) {
  return (Object.entries(filters) as [FilterKey, string[]][])
    .map(([key, values]) => {
      const text = filterText(key, values);
      if (key === "tag" || key === "relationship") return text;
      if (key === "met") return `Met at ${text}`;
      if (key === "upcoming") return "Next 90 Days";
      if (key === "starred") return "Starred";
      return `${FILTER_LABELS[key]}: ${text}`;
    })
    .join(", ");
}
