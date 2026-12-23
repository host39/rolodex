import { paintBars } from "@web/shell";
import { useEffect, useState } from "react";

export const THEMES = ["Light", "Dark", "System"] as const;
export const ACCENTS = ["Blue", "Green", "Rust", "Purple", "Ink"] as const;
export const VIEWS = ["List", "Cards", "Relationships"] as const;
export const SORTS = ["First Name", "Last Name", "Recently Added"] as const;
export const COLUMNS = [
  "Phone",
  "Email",
  "Work",
  "Relationship",
  "Labels",
  "Where Met",
  "Birthday",
] as const;

export type View = (typeof VIEWS)[number];
export type Column = (typeof COLUMNS)[number];

export interface Preferences {
  theme: (typeof THEMES)[number];
  accent: (typeof ACCENTS)[number];
  view: View;
  sort: (typeof SORTS)[number];
  descending: boolean;
  starredFirst: boolean;
  columns: Column[];
  /** Days before a birthday, -1 for never. */
  birthdayReminders: number;
  /** The day on which the person closed the reminder. */
  remindedOn: string;
  reviewBanner: boolean;
  syncNewContacts: boolean;
  /** Minutes without input before the page locks, 0 for never. */
  lockAfter: number;
  /** Duplicate pairs the owner said are different people. */
  distinct: string[];
}

export type SetPreference = <Key extends keyof Preferences>(
  key: Key,
  value: Preferences[Key]
) => void;

const STORAGE_KEY = "rolodex.preferences";
const DEFAULTS: Preferences = {
  theme: "System",
  accent: "Blue",
  view: "List",
  sort: "First Name",
  descending: false,
  starredFirst: true,
  columns: ["Phone", "Email", "Work", "Relationship", "Labels"],
  birthdayReminders: 3,
  remindedOn: "",
  reviewBanner: true,
  syncNewContacts: false,
  lockAfter: 15,
  distinct: [],
};

function load(): Preferences {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") };
  } catch {
    return DEFAULTS;
  }
}

export function usePreferences(): [Preferences, SetPreference] {
  const [preferences, setPreferences] = useState(load);
  const { theme, accent } = preferences;

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
    } catch {
      // Storage can be off or full. The choice then lasts until the page closes.
    }
  }, [preferences]);

  useEffect(() => {
    const system = matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "Dark" || (theme === "System" && system.matches);
      document.documentElement.dataset.theme = dark ? "Dark" : "Light";
      document.documentElement.dataset.accent = accent;
      paintBars();
    };
    apply();
    system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [theme, accent]);

  return [preferences, (key, value) => setPreferences((current) => ({ ...current, [key]: value }))];
}
