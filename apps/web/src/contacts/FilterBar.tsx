import { Popover } from "@web/components/Controls";
import { FILTER_LABELS, filterText, plural } from "@web/format";
import type { Facet, FacetKey, FilterKey, Filters, Overview } from "@web/types";
import { useCount } from "@web/vault";
import {
  Cake,
  ChevronDown,
  Heart,
  ListFilter,
  type LucideIcon,
  Search,
  Star,
  Tag,
  UsersRound,
  X,
} from "lucide-react";
import { useState } from "react";

export function without(filters: Filters, key: FilterKey): Filters {
  const { [key]: _removed, ...rest } = filters;
  return rest;
}

export function withValues(filters: Filters, key: FilterKey, values: string[]): Filters {
  return values.length ? { ...filters, [key]: values } : without(filters, key);
}

export const toggled = (values: string[] = [], value: string) =>
  values.includes(value) ? values.filter((item) => item !== value) : [...values, value];

export function CheckList({
  facets,
  values,
  change,
}: {
  facets: Facet[];
  values: string[];
  change: (values: string[]) => void;
}) {
  return facets.map(({ value, count }) => (
    <label key={value} className="check">
      <input
        type="checkbox"
        checked={values.includes(value)}
        onChange={() => change(toggled(values, value))}
      />
      <span className="grow">{value}</span>
      <small>{count.toLocaleString("en")}</small>
    </label>
  ));
}

function FacetPicker({
  name,
  facets,
  filters,
  change,
  close,
}: {
  name: FacetKey;
  facets: Facet[];
  filters: Filters;
  change: (filters: Filters) => void;
  close: () => void;
}) {
  const [draft, setDraft] = useState(filters[name] ?? []);
  const [text, setText] = useState("");
  const count = useCount(withValues(filters, name, draft));
  const apply = (values: string[]) => {
    change(withValues(filters, name, values));
    close();
  };
  const shown = facets.filter(({ value }) => value.toLowerCase().includes(text.toLowerCase()));
  return (
    <>
      <div className="popover-search">
        <Search />
        <input
          aria-label={`Find ${FILTER_LABELS[name]}`}
          value={text}
          // biome-ignore lint/a11y/noAutofocus: the owner just opened this picker to type or choose
          autoFocus
          onChange={(event) => setText(event.target.value)}
        />
      </div>
      <div className="choices">
        <CheckList facets={shown} values={draft} change={setDraft} />
        {!shown.length && <small>Nothing to Choose Yet</small>}
      </div>
      <footer>
        <button type="button" className="button quiet" onClick={() => apply([])}>
          Clear
        </button>
        <span className="grow" />
        <button type="button" className="button accent" onClick={() => apply(draft)}>
          Show {count?.toLocaleString("en")}
        </button>
      </footer>
    </>
  );
}

const PICKERS: [FacetKey, LucideIcon][] = [
  ["tag", Tag],
  ["met", UsersRound],
  ["relationship", Heart],
];
const FLAGS: [FilterKey, LucideIcon][] = [
  ["starred", Star],
  ["upcoming", Cake],
];
const OWN_CHIP = new Set<string>(["tag", "met", "relationship", "starred", "upcoming"]);

export function FilterBar({
  filters,
  change,
  overview,
  phone,
  more,
}: {
  filters: Filters;
  change: (filters: Filters) => void;
  overview: Overview;
  phone: boolean;
  /** Opens every filter. */
  more: () => void;
}) {
  const others = (Object.keys(filters) as FilterKey[]).filter((key) => !OWN_CHIP.has(key));
  const remove = (key: FilterKey) => change(without(filters, key));
  return (
    <div className="filters">
      {FLAGS.map(([key, Icon]) => (
        <button
          type="button"
          key={key}
          className={`chip chip-${key}`}
          aria-pressed={Boolean(filters[key])}
          onClick={() => (filters[key] ? remove(key) : change({ ...filters, [key]: ["true"] }))}
        >
          <Icon />
          {FILTER_LABELS[key]}
          {filters[key] && <X />}
        </button>
      ))}
      {PICKERS.map(([key, Icon]) => {
        const values = filters[key];
        const text = (
          <>
            <Icon />
            {FILTER_LABELS[key]}
            {values ? <span className="value">: {filterText(key, values)}</span> : null}
          </>
        );
        if (phone)
          return (
            <button
              type="button"
              key={key}
              className={`chip chip-${key}`}
              aria-pressed={Boolean(values)}
              onClick={more}
            >
              {text}
            </button>
          );
        return (
          <Popover
            key={key}
            button={(props) => (
              <span className="chip" data-on={Boolean(values)}>
                <button type="button" {...props}>
                  {text}
                  {!values && <ChevronDown />}
                </button>
                {values && (
                  <button
                    type="button"
                    aria-label={`Remove ${FILTER_LABELS[key]}`}
                    onClick={() => remove(key)}
                  >
                    <X />
                  </button>
                )}
              </span>
            )}
          >
            {(close) => (
              <FacetPicker
                name={key}
                facets={overview.facets[key]}
                {...{ filters, change, close }}
              />
            )}
          </Popover>
        );
      })}
      {others.map((key) => (
        <button
          type="button"
          key={key}
          className="chip"
          aria-pressed="true"
          aria-label={`Remove ${FILTER_LABELS[key]}`}
          onClick={() => remove(key)}
        >
          {FILTER_LABELS[key]}
          <span className="value">: {filterText(key, filters[key] ?? [])}</span>
          <X />
        </button>
      ))}
      <button type="button" className="chip chip-more" aria-label="More Filters" onClick={more}>
        <ListFilter />
        <span className="desktop-only">More Filters</span>
      </button>
      {Object.keys(filters).length > 0 && (
        <button type="button" className="clear" onClick={() => change({})}>
          Clear
        </button>
      )}
    </div>
  );
}

export const showText = (count?: number) =>
  count === undefined ? "Show Contacts" : `Show ${plural(count, "Contact")}`;
