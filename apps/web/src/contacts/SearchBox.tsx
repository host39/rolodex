import { contacts } from "@web/api";
import { IconButton } from "@web/components/Controls";
import { Avatar } from "@web/components/Person";
import { FILTER_LABELS, job, plural } from "@web/format";
import { useBack } from "@web/phone";
import type { Contact, Facet, FacetKey, Filters, Link, Overview } from "@web/types";
import { useRead } from "@web/vault";
import { ArrowLeft, Building2, MapPin, Search, Sparkles, Tag, UsersRound } from "lucide-react";
import { type RefObject, useCallback, useEffect, useRef } from "react";

const SUGGESTED: [FacetKey, typeof Search][] = [
  ["met", UsersRound],
  ["employer", Building2],
  ["tag", Tag],
  ["city", MapPin],
];

function suggestions(facets: Overview["facets"], text: string) {
  const found: { key: FacetKey; Icon: typeof Search; facet: Facet }[] = [];
  for (const [key, Icon] of SUGGESTED)
    for (const facet of facets[key])
      if (facet.value.toLowerCase().includes(text.toLowerCase())) found.push({ key, Icon, facet });
  return found.slice(0, 4);
}

function Results({
  text,
  overview,
  linksOf,
  open,
  filter,
  showAll,
}: {
  text: string;
  overview: Overview;
  linksOf: (id: string) => Link[];
  open: (contact: Contact) => void;
  filter: (filters: Filters) => void;
  showAll: () => void;
}) {
  const read = useCallback((signal: AbortSignal) => contacts.search({ q: [text] }, signal), [text]);
  const { result, error, loading } = useRead(read, 200);
  const found = suggestions(overview.facets, text);
  return (
    <>
      {found.length > 0 && (
        <section className="as-filters">
          <h4>Turn Into a Filter</h4>
          {found.map(({ key, Icon, facet }) => (
            <button
              type="button"
              key={`${key} ${facet.value}`}
              className="menu-item"
              onClick={() => filter({ [key]: [facet.value] })}
            >
              <Icon />
              <span className="grow">
                {FILTER_LABELS[key]} Is {facet.value}
              </span>
              <small>{facet.count === 1 ? "1 Person" : `${facet.count} People`}</small>
            </button>
          ))}
        </section>
      )}
      <section>
        <h4>
          Contacts
          {result && !loading && ` · ${result.length.toLocaleString("en")}`}
        </h4>
        {error && <p role="alert">{error}</p>}
        {!result && !error && <p role="status">Searching…</p>}
        {result?.length === 0 && !loading && <p>No Matching Contacts</p>}
        {result?.slice(0, 5).map((contact) => (
          <button
            type="button"
            key={contact.id}
            className="menu-item tall"
            onClick={() => open(contact)}
          >
            <Avatar name={contact.data.name} contact={contact} size={34} />
            <span>
              <strong>{contact.data.name}</strong>
              <small>
                {job(contact.data) ||
                  linksOf(contact.id)[0]?.label ||
                  (contact.data.met && `Met at ${contact.data.met}`)}
              </small>
            </span>
          </button>
        ))}
      </section>
      <footer>
        <small className="grow">
          Searches Names, Numbers, Notes, Labels and Relationships. Press Enter to See All.
        </small>
        {result && result.length > 0 && (
          <button type="button" className="button" onClick={showAll}>
            See {plural(result.length, "Contact")}
          </button>
        )}
      </footer>
    </>
  );
}

export interface SearchState {
  text: string;
  open: boolean;
  asking: boolean;
}

export function SearchBox({
  input,
  state,
  change,
  apply,
  chooseFilters,
  ...results
}: {
  input: RefObject<HTMLInputElement | null>;
  state: SearchState;
  change: (state: SearchState) => void;
  overview: Overview;
  linksOf: (id: string) => Link[];
  open: (contact: Contact) => void;
  apply: (filters: Filters) => void;
  chooseFilters: () => void;
}) {
  const area = useRef<HTMLDivElement>(null);
  const { text, asking } = state;
  const query = text.trim();
  const panel = state.open && (asking || query);
  const close = () => change({ text: "", open: false, asking: false });
  useBack(state.open, () => {
    close();
    input.current?.blur();
  });
  const mode = (next: boolean) => {
    change({ text, open: true, asking: next });
    input.current?.focus();
  };

  useEffect(() => {
    if (!state.open) return;
    const outside = (event: PointerEvent) => {
      if (!area.current?.contains(event.target as Node)) change({ ...state, open: false });
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [state, change]);

  return (
    <div className={`search ${panel ? "active" : ""}`} ref={area}>
      <form
        className="search-box"
        onSubmit={(event) => {
          event.preventDefault();
          if (query && !asking) apply({ q: [query] });
        }}
      >
        {panel ? (
          <span className="phone-only">
            <IconButton name="Back" onClick={close}>
              <ArrowLeft />
            </IconButton>
          </span>
        ) : null}
        {asking ? <Sparkles /> : <Search />}
        <input
          ref={input}
          aria-label={asking ? "Ask AI" : "Search"}
          type="search"
          maxLength={512}
          placeholder={asking ? "Ask About Your Contacts" : "Search"}
          value={text}
          onClick={() => state.open || change({ ...state, open: true })}
          onChange={({ target }) => change({ text: target.value, open: true, asking })}
          onKeyDown={(event) => {
            if (event.key !== "Escape") return;
            close();
            event.currentTarget.blur();
          }}
        />
        {!text && <kbd className="desktop-only">Ctrl K</kbd>}
        <span className="search-mode">
          <button
            type="button"
            className="desktop-only"
            aria-pressed={!asking}
            onClick={() => mode(false)}
          >
            <Search />
            Search
          </button>
          <button
            type="button"
            aria-label="Ask AI"
            aria-pressed={asking}
            onClick={() => mode(!asking)}
          >
            <Sparkles />
            <span className="desktop-only">Ask AI</span>
          </button>
        </span>
      </form>
      {panel && (
        <div className="popover search-panel">
          {asking ? (
            <section className="ask">
              <strong>No Assistant Is Connected to This Page</strong>
              <p>
                Ask Through Your Own Assistant Over MCP, Then Review What It Suggests Here. Filters
                Answer Most Questions Right Away.
              </p>
              <button
                type="button"
                className="button accent"
                onClick={() => {
                  close();
                  chooseFilters();
                }}
              >
                Choose Filters
              </button>
            </section>
          ) : (
            <Results
              text={query}
              overview={results.overview}
              linksOf={results.linksOf}
              filter={apply}
              open={results.open}
              showAll={() => apply({ q: [query] })}
            />
          )}
        </div>
      )}
    </div>
  );
}
