import { CHANGED, contacts, keys } from "@web/api";
import { phonebook } from "@web/phonebook";
import type { Changes, Contact, Filters, Link, Overview, Unsent } from "@web/types";
import { useCallback, useEffect, useMemo, useState } from "react";

const EMPTY: Overview & { unsent: Unsent } = {
  unsent: { count: 0, conflicts: [] },
  records: [],
  links: {},
  facets: { met: [], tag: [], relationship: [], employer: [], city: [], hasCustom: [] },
  duplicates: [],
  fixes: [],
  views: [],
  relationshipPairs: [],
};

export const message = (reason: unknown) =>
  reason instanceof Error ? reason.message : "Something Went Wrong";

/** Runs a read, and drops its answer once the inputs change or the page goes away. */
export function useRead<Result>(
  read: (signal: AbortSignal) => Promise<Result>,
  delay = 0
): { result?: Result; error: string; loading: boolean } {
  const [state, setState] = useState<{ result?: Result; error: string; loading: boolean }>({
    error: "",
    loading: true,
  });
  useEffect(() => {
    const controller = new AbortController();
    setState((current) => ({ ...current, loading: true }));
    const timer = setTimeout(async () => {
      try {
        const result = await read(controller.signal);
        if (!controller.signal.aborted) setState({ result, error: "", loading: false });
      } catch (reason) {
        if (!controller.signal.aborted)
          setState((current) => ({ ...current, error: message(reason), loading: false }));
      }
    }, delay);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [read, delay]);
  return state;
}

/** How many contacts a set of filters finds, `undefined` until they are counted. */
export function useCount(filters: Filters) {
  const query = JSON.stringify(filters);
  const read = useCallback(
    async () => ({
      query,
      count: (await contacts.search(JSON.parse(query))).length,
    }),
    [query]
  );
  const { result } = useRead(read, 150);
  return result?.query === query ? result.count : undefined;
}

export interface Vault extends Overview {
  unsent: Unsent;
  people: Map<string, Contact>;
  /** Contacts matching the filters, or everyone. */
  results: Contact[];
  loading: boolean;
  error: string;
  linksOf: (id: string) => Link[];
  refresh: () => void;
  create: (data: Changes) => Promise<Contact>;
  update: (contact: Contact, changes: Changes) => Promise<Contact>;
  /** Changes contacts one by one, stops at the first failure and reads the vault once after. */
  updateEach: (
    group: Contact[],
    change: (contact: Contact) => Changes,
    saved: (contact: Contact) => void
  ) => Promise<void>;
}

export function useVault(filters: Filters): Vault {
  const [version, setVersion] = useState(0);
  const [saved, setSaved] = useState<Map<string, Contact>>(new Map());
  const refresh = useCallback(() => setVersion((value) => value + 1), []);
  useEffect(() => {
    window.addEventListener(CHANGED, refresh);
    return () => window.removeEventListener(CHANGED, refresh);
  }, [refresh]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new version asks for a new read
  const readOverview = useCallback(
    async (signal: AbortSignal) => {
      const overview = { ...(await contacts.overview()), unsent: await keys.unsent() };
      if (!signal.aborted) setSaved(new Map());
      phonebook.update();
      return overview;
    },
    [version]
  );
  const everyone = useRead(readOverview);

  const query = JSON.stringify(filters);
  const filtered = query !== "{}";
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new version asks for a new read
  const readMatches = useCallback(
    async () =>
      query === "{}"
        ? { query, records: [] }
        : { query, records: await contacts.search(JSON.parse(query)) },
    [query, version]
  );
  const matches = useRead(readMatches);

  const overview = everyone.result ?? EMPTY;
  // Shows a save at once, before the next full read answers.
  const records = useMemo(() => {
    const known = new Set(overview.records.map(({ id }) => id));
    return [
      ...overview.records.map((record) => saved.get(record.id) ?? record),
      ...[...saved.values()].filter(({ id }) => !known.has(id)),
    ].filter(({ data }) => !data.archived);
  }, [overview, saved]);
  const people = useMemo(() => new Map(records.map((record) => [record.id, record])), [records]);

  const current = matches.result?.query === query;
  const results = filtered
    ? (current ? (matches.result?.records ?? []) : [])
        .filter(({ id }) => people.has(id) || everyone.loading)
        .map((record) => {
          const change = saved.get(record.id);
          return change ? { ...change, upcoming: record.upcoming } : record;
        })
    : records;

  function keep(contact: Contact) {
    setSaved((entries) => new Map(entries).set(contact.id, contact));
  }

  return {
    ...overview,
    records,
    people,
    results,
    loading: filtered ? !current && !matches.error : !everyone.result && !everyone.error,
    error: everyone.error || (filtered ? matches.error : ""),
    linksOf: (id) => overview.links[id] ?? [],
    refresh,
    async create(data) {
      const contact = await contacts.create(data);
      keep(contact);
      refresh();
      return contact;
    },
    async update(contact, changes) {
      const updated = await contacts.update(contact, changes);
      keep(updated);
      refresh();
      return updated;
    },
    async updateEach(group, change, saved) {
      try {
        for (const contact of group) {
          keep(await contacts.update(contact, change(contact)));
          saved(contact);
        }
      } finally {
        refresh();
      }
    },
  };
}
