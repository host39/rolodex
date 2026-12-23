import { views } from "@web/api";
import { Failure, Toggle } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { CheckList, showText, toggled, viewOf, withValues } from "@web/contacts/FilterBar";
import { FILTER_LABELS, FILTER_VALUES, filterHeading, filterText } from "@web/format";
import type { Facet, FacetKey, FilterKey, Filters, Overview } from "@web/types";
import { message, useCount } from "@web/vault";
import { useId, useState } from "react";

const SEVERAL = "\0several";

interface Props {
  filters: Filters;
  overview: Overview;
  change: (filters: Filters) => void;
  close: () => void;
}

function useDraft({ filters, overview, change, close }: Props) {
  const [draft, setDraft] = useState(filters);
  const [wish, setWish] = useState<{ on?: boolean; name?: string }>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const count = useCount(draft);
  const view = viewOf(overview.views, draft);
  const on = wish.on ?? Boolean(view);
  const name = wish.name ?? view?.name ?? filterHeading(draft).slice(0, 64);
  async function show() {
    setBusy(true);
    setError("");
    try {
      if (on && Object.keys(draft).length && name !== view?.name) await views.save(name, draft);
      if (!on && view) await views.remove(view.id);
      change(draft);
      close();
    } catch (reason) {
      setError(message(reason));
      setBusy(false);
    }
  }
  return {
    draft,
    count,
    set: (key: FilterKey, values: string[]) => setDraft(withValues(draft, key, values)),
    clear: () => {
      change({});
      close();
    },
    show,
    busy,
    saveAsView: Object.keys(draft).length > 0 && (
      <>
        <Toggle
          label="Save as a View"
          description="Shows Up Next to the Filters, Like a Label"
          value={on}
          toggle={(on) => setWish({ ...wish, on })}
        />
        {on && (
          <label className="field">
            Name of the View
            <input
              required
              maxLength={64}
              value={name}
              onChange={({ target }) => setWish({ ...wish, name: target.value })}
            />
          </label>
        )}
        <Failure text={error} />
      </>
    ),
  };
}

function Choice({
  name,
  values = [],
  options = Object.keys(FILTER_VALUES[name] ?? {}).map((value) => ({ value })),
  any = "Any",
  set,
}: {
  name: FilterKey;
  values?: string[];
  options?: { value: string }[];
  any?: string;
  set: (key: FilterKey, values: string[]) => void;
}) {
  return (
    <label className="field">
      {FILTER_LABELS[name]}
      <select
        value={values.length > 1 ? SEVERAL : (values[0] ?? "")}
        onChange={({ target }) =>
          target.value !== SEVERAL && set(name, target.value ? [target.value] : [])
        }
      >
        <option value="">{any}</option>
        {values.length > 1 && <option value={SEVERAL}>{filterText(name, values)}</option>}
        {options.map(({ value }) => (
          <option key={value} value={value}>
            {filterText(name, [value])}
          </option>
        ))}
      </select>
    </label>
  );
}

function Contains({
  name,
  values = [],
  facets,
  set,
}: {
  name: FacetKey;
  values?: string[];
  facets: Facet[];
  set: (key: FilterKey, values: string[]) => void;
}) {
  const list = useId();
  return (
    <label className="field">
      {FILTER_LABELS[name]}
      <input
        list={list}
        value={values.join(", ")}
        onChange={({ target }) => set(name, target.value ? [target.value] : [])}
      />
      <datalist id={list}>
        {facets.map(({ value }) => (
          <option key={value} value={value} />
        ))}
      </datalist>
    </label>
  );
}

export function MoreFilters(props: Props) {
  const { draft, count, set, clear, show, busy, saveAsView } = useDraft(props);
  const { facets } = props.overview;
  return (
    <Dialog title="More Filters" close={props.close}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          show();
        }}
      >
        <div className="grid">
          <Choice name="tag" values={draft.tag} options={facets.tag} set={set} />
          <Choice name="met" values={draft.met} options={facets.met} set={set} />
          <Contains name="employer" values={draft.employer} facets={facets.employer} set={set} />
          <Contains name="city" values={draft.city} facets={facets.city} set={set} />
          <Choice
            name="relationship"
            values={draft.relationship}
            options={facets.relationship}
            set={set}
          />
          <Choice name="birthdayMonth" values={draft.birthdayMonth} any="Any Month" set={set} />
          <Choice name="phone_sync" values={draft.phone_sync} set={set} />
          <Choice name="lastEdited" values={draft.lastEdited} any="Any Time" set={set} />
          <Choice name="hasBirthday" values={draft.hasBirthday} set={set} />
          <Choice name="hasPhoto" values={draft.hasPhoto} set={set} />
        </div>
        {facets.hasCustom.length > 0 && (
          <>
            <h4>Custom Fields</h4>
            <div className="wrap">
              {facets.hasCustom.map(({ value }) => (
                <button
                  type="button"
                  key={value}
                  className="chip"
                  aria-pressed={Boolean(draft.hasCustom?.includes(value))}
                  onClick={() => set("hasCustom", toggled(draft.hasCustom, value))}
                >
                  {value}
                  {draft.hasCustom?.includes(value) && ": Has Any"}
                </button>
              ))}
            </div>
          </>
        )}
        {saveAsView}
        <footer>
          <button type="button" className="button quiet" onClick={clear}>
            Clear All
          </button>
          <span className="grow" />
          <button type="button" className="button quiet" onClick={props.close}>
            Cancel
          </button>
          <button type="submit" className="button accent" disabled={busy}>
            {showText(count)}
          </button>
        </footer>
      </form>
    </Dialog>
  );
}

/** The phone version, a sheet with the filters used most. */
export function FilterSheet(props: Props) {
  const { draft, count, set, clear, show, busy, saveAsView } = useDraft(props);
  const { facets } = props.overview;
  const chips = (key: FacetKey) => (
    <div className="wrap">
      {facets[key].map(({ value }) => (
        <button
          type="button"
          key={value}
          className="chip"
          aria-pressed={Boolean(draft[key]?.includes(value))}
          onClick={() => set(key, toggled(draft[key], value))}
        >
          {value}
        </button>
      ))}
    </div>
  );
  const flag = (key: FilterKey) => (
    <Toggle
      label={FILTER_LABELS[key]}
      value={draft[key]?.[0] === "true"}
      toggle={(on) => set(key, on ? ["true"] : [])}
    />
  );
  const empty = !facets.tag.length && !facets.met.length && !facets.relationship.length;
  return (
    <Dialog title="Filters" kind="sheet" close={props.close}>
      {empty && <Failure text="Add Labels or Where You Met to Filter by Them" />}
      {facets.tag.length > 0 && (
        <>
          <h4>Label</h4>
          {chips("tag")}
        </>
      )}
      {facets.met.length > 0 && (
        <>
          <h4>Where Met</h4>
          <CheckList
            facets={facets.met}
            values={draft.met ?? []}
            change={(values) => set("met", values)}
          />
        </>
      )}
      {facets.relationship.length > 0 && (
        <>
          <h4>Relationship</h4>
          {chips("relationship")}
        </>
      )}
      <h4>More</h4>
      {flag("starred")}
      {flag("upcoming")}
      {flag("phone_sync")}
      <h4>{FILTER_LABELS.lastEdited}</h4>
      <div className="wrap">
        {Object.entries(FILTER_VALUES.lastEdited ?? {}).map(([value, text]) => {
          const on = draft.lastEdited?.[0] === value;
          return (
            <button
              type="button"
              key={value}
              className="chip"
              aria-pressed={on}
              onClick={() => set("lastEdited", on ? [] : [value])}
            >
              {text}
            </button>
          );
        })}
      </div>
      {saveAsView}
      <footer className="sticky">
        <button type="button" className="button quiet" onClick={clear}>
          Clear All
        </button>
        <button type="button" className="button accent grow" disabled={busy} onClick={show}>
          {showText(count)}
        </button>
      </footer>
    </Dialog>
  );
}
