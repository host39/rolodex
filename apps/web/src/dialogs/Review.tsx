import { duplicates, keys, proposals } from "@web/api";
import { Failure, IconButton, Tabs } from "@web/components/Controls";
import { DropFile } from "@web/components/DropFile";
import { Avatar } from "@web/components/Person";
import { entry, fieldLabel, fieldText, filterHeading, job, plural } from "@web/format";
import { readText } from "@web/media";
import type {
  Changes,
  Conflict,
  Contact,
  ContactData,
  Duplicate,
  Fix,
  ProposalPreview,
  ViewChanges,
} from "@web/types";
import { message, useRead, type Vault } from "@web/vault";
import { ArrowLeftRight, Briefcase, type LucideIcon, Mail, Phone } from "lucide-react";
import { useCallback, useState } from "react";

const TABS = ["Suggestions", "Duplicates", "Fix", "Conflicts"] as const;
const MAX_PROPOSAL = 8 * 1024;

export const pairKey = ({ left, right }: Duplicate) => [left, right].sort().join(" ");

const summary = ({ data }: Contact): [LucideIcon, string, string | undefined][] => [
  [Mail, "Email", entry(data.custom, "Email")],
  [Phone, "Phone", data.numbers?.join(", ")],
  [Briefcase, "Work", job(data)],
];

function Side({ contact, open }: { contact: Contact; open: (id: string) => void }) {
  return (
    <div className="side">
      <button type="button" className="menu-item tall" onClick={() => open(contact.id)}>
        <Avatar name={contact.data.name} contact={contact} size={36} />
        <h3>{contact.data.name}</h3>
      </button>
      <dl>
        {summary(contact).map(([Icon, label, text]) => (
          <div key={label} className="fact">
            <Icon />
            <div>
              <dd>{text || "None"}</dd>
              <dt>{label}</dt>
            </div>
          </div>
        ))}
      </dl>
    </div>
  );
}

function Pair({
  primary,
  secondary,
  reasons,
  swap,
  distinct,
  merged,
  open,
}: {
  primary: Contact;
  secondary: Contact;
  reasons: string[];
  swap: () => void;
  distinct: () => void;
  merged: () => void;
  open: (id: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  // The revisions are part of the key, so an edit elsewhere brings a new plan.
  const versions = `${primary.revision} ${secondary.revision}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new revision asks for a new plan
  const read = useCallback(
    () => duplicates.plan(primary.id, secondary.id),
    [primary.id, secondary.id, versions]
  );
  const { result: plan, error: failure, loading } = useRead(read);
  async function merge() {
    if (!plan) return;
    setBusy(true);
    setError("");
    try {
      await duplicates.merge(primary.id, secondary.id, plan);
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
      merged();
    }
  }
  const added = Object.keys(plan?.changes ?? {}).map(fieldLabel);
  return (
    <>
      <p>
        {reasons.join(", ")}. Merging Adds What Is Missing, Keeps the First Contact’s Values Where
        They Differ, and Moves the Other to Archived.
      </p>
      <div className="compare">
        <Side contact={primary} open={open} />
        <IconButton name="Switch Direction" disabled={busy} onClick={swap}>
          <ArrowLeftRight />
        </IconButton>
        <Side contact={secondary} open={open} />
      </div>
      {plan && !loading && (
        <p>
          <strong>Adds</strong> {added.join(", ") || "Nothing New"}
          {plan.conflicts.length > 0 && (
            <>
              {" · "}
              <strong>Keeps</strong> {plan.conflicts.map(fieldLabel).join(", ")}
            </>
          )}
        </p>
      )}
      <Failure text={error || failure} />
      <footer>
        <button type="button" className="button" disabled={busy} onClick={distinct}>
          Not the Same Person
        </button>
        <button
          type="button"
          className="button accent"
          disabled={busy || loading || !plan}
          onClick={merge}
        >
          Merge Into {primary.data.name}
        </button>
      </footer>
    </>
  );
}

/** Probable mistakes, each with a way to put it right. */
function Fixes({
  fixes,
  people,
  edit,
  update,
}: {
  fixes: Fix[];
  people: Map<string, Contact>;
  edit: (id: string) => void;
  update: Vault["updateEach"];
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const ready = fixes.filter(({ changes }) => changes);
  async function use(chosen: Fix[]) {
    setBusy(true);
    setError("");
    // A contact with several problems is saved once.
    const changes = new Map<string, Changes>();
    for (const fix of chosen) changes.set(fix.id, { ...changes.get(fix.id), ...fix.changes });
    const group = [...changes.keys()].flatMap((id) => people.get(id) ?? []);
    try {
      await update(
        group,
        ({ id }) => changes.get(id) ?? {},
        () => {}
      );
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
    }
  }
  if (!fixes.length) return <p>Nothing to Fix</p>;
  return (
    <fieldset disabled={busy}>
      <table>
        <thead>
          <tr>
            <th>Contact</th>
            <th>Problem</th>
            <th className="hidden">Action</th>
          </tr>
        </thead>
        <tbody>
          {fixes.map((fix) => (
            <tr key={fix.id + fix.problem + fix.found}>
              <td>
                <strong>{people.get(fix.id)?.data.name}</strong>
              </td>
              <td>
                {fix.problem}
                {fix.found && <small>{fix.found}</small>}
              </td>
              <td>
                <button
                  type="button"
                  className="button"
                  onClick={() => (fix.changes ? use([fix]) : edit(fix.id))}
                >
                  {fix.changes ? "Fix" : "Edit"}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {ready.length > 1 && (
        <footer>
          <button type="button" className="button accent" onClick={() => use(ready)}>
            Fix {plural(ready.length, "Problem")}
          </button>
        </footer>
      )}
      <Failure text={error} />
    </fieldset>
  );
}

function sideText(side: Changes | ViewChanges, key: string) {
  if ("filters" in side && key === "filters") return filterHeading(side.filters ?? {});
  return fieldText((side as Changes)[key as keyof ContactData]);
}

/** What this device changed without a connection, next to what another device made of it. */
function Conflicts({ conflicts, refresh }: { conflicts: Conflict[]; refresh: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function settle(id: string, keepMine: boolean) {
    setBusy(true);
    setError("");
    try {
      await keys.settle(id, keepMine);
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
      refresh();
    }
  }
  if (!conflicts.length) return <p>Nothing Was Changed on Two Devices at Once</p>;
  return (
    <fieldset disabled={busy}>
      <p>These Changed Here Without a Connection and on Another Device. Choose What Stays.</p>
      {conflicts.map(({ id, name, mine, theirs }) => {
        const fields = [...new Set([...Object.keys(mine ?? {}), ...Object.keys(theirs ?? {})])];
        return (
          <section key={id} aria-label={name}>
            <span className="row">
              <Avatar name={name} size={28} />
              <strong>{name}</strong>
            </span>
            {mine && theirs ? (
              <table>
                <thead>
                  <tr>
                    <th>Field</th>
                    <th>Here</th>
                    <th>On the Other Device</th>
                  </tr>
                </thead>
                <tbody>
                  {fields.map((key) => (
                    <tr key={key}>
                      <td>{fieldLabel(key)}</td>
                      <td>{sideText(mine, key)}</td>
                      <td>{sideText(theirs, key)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p>
                {mine
                  ? "Another Device Deleted This. Photos and Files on the Server Are Gone."
                  : "You Deleted This Here, and Another Device Changed It."}
              </p>
            )}
            <footer>
              <button type="button" className="button" onClick={() => settle(id, false)}>
                {theirs ? "Use the Other" : "Delete It Here, Too"}
              </button>
              <button type="button" className="button accent" onClick={() => settle(id, true)}>
                {mine ? "Keep Mine" : "Delete It Everywhere"}
              </button>
            </footer>
          </section>
        );
      })}
      <Failure text={error} />
    </fieldset>
  );
}

function Suggestions({ refresh }: { refresh: () => void }) {
  const [text, setText] = useState("");
  const [preview, setPreview] = useState<ProposalPreview>();
  const [saved, setSaved] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
    }
  }
  function edit(value: string) {
    setText(value);
    setPreview(undefined);
    setSaved("");
  }
  const show = (value: string) =>
    run(async () => {
      edit(value);
      setPreview(await proposals.preview(value));
    });
  const use = () =>
    run(async () => {
      const contact = await proposals.apply(text);
      edit("");
      setSaved(`Saved to ${contact.data.name}`);
      refresh();
    });
  const changes = Object.entries(preview?.changes ?? {}) as [
    keyof ContactData,
    Changes[keyof ContactData],
  ][];
  return (
    <fieldset disabled={busy}>
      {preview ? (
        <>
          <table className="suggestions">
            <thead>
              <tr>
                <th>Contact</th>
                <th>Field</th>
                <th>Now</th>
                <th>Suggested, Not Verified</th>
              </tr>
            </thead>
            <tbody>
              {changes.map(([key, value]) => (
                <tr key={key}>
                  <td>
                    <span className="row">
                      <Avatar name={preview.name} size={28} />
                      <strong>{preview.name}</strong>
                    </span>
                  </td>
                  <td>{fieldLabel(key)}</td>
                  <td>{fieldText(preview.current[key])}</td>
                  <td>
                    <span className="suggestion">{fieldText(value)}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p>A Suggested List or Group of Fields Replaces the Whole Current One.</p>
          <footer>
            <button type="button" className="button quiet" onClick={() => edit("")}>
              Dismiss
            </button>
            <button type="button" className="button accent" onClick={use}>
              {changes.length > 1 ? `Use All ${changes.length}` : "Use"}
            </button>
          </footer>
        </>
      ) : (
        <>
          <p>
            Your Assistant Can Only Suggest. Open a Suggestion It Gave You Over MCP to Compare It
            With What You Have.
          </p>
          <DropFile
            label="Drop a Suggestion File Here"
            accept=".json,application/json"
            pick={(file) => run(async () => show(await readText(file, MAX_PROPOSAL)))}
          />
          <label className="field">
            Or Paste It Here
            <textarea
              rows={3}
              spellCheck="false"
              value={text}
              onChange={({ target }) => edit(target.value)}
            />
          </label>
          {saved && <p role="status">{saved}</p>}
          <footer>
            <button
              type="button"
              className="button accent"
              disabled={!text.trim()}
              onClick={() => show(text)}
            >
              Compare
            </button>
          </footer>
        </>
      )}
      <Failure text={error} />
    </fieldset>
  );
}

export function Review({
  conflicts,
  pairs,
  fixes,
  people,
  open,
  edit,
  update,
  distinct,
  refresh,
}: {
  conflicts: Conflict[];
  pairs: Duplicate[];
  fixes: Fix[];
  people: Map<string, Contact>;
  open: (id: string) => void;
  edit: (id: string) => void;
  update: Vault["updateEach"];
  distinct: (pair: Duplicate) => void;
  refresh: () => void;
}) {
  const [tab, setTab] = useState<(typeof TABS)[number]>(() => {
    if (conflicts.length) return "Conflicts";
    if (pairs.length) return "Duplicates";
    return fixes.length ? "Fix" : "Suggestions";
  });
  const [chosen, choose] = useState("");
  const [swapped, setSwapped] = useState(false);
  const pair = pairs.find((item) => pairKey(item) === chosen) ?? pairs[0];
  const [left, right] = pair ? [people.get(pair.left), people.get(pair.right)] : [];
  return (
    <>
      <Tabs
        options={TABS}
        value={tab}
        change={setTab}
        counts={{ Duplicates: pairs.length, Fix: fixes.length, Conflicts: conflicts.length }}
      />
      {tab === "Conflicts" && <Conflicts {...{ conflicts, refresh }} />}
      {tab === "Fix" && <Fixes {...{ fixes, people, edit, update }} />}
      {tab === "Suggestions" && <Suggestions refresh={refresh} />}
      {tab === "Duplicates" && (
        <>
          {!pairs.length && <p>No Possible Duplicates</p>}
          <div className="wrap">
            {pairs.length > 1 &&
              pairs.map((item) => (
                <button
                  type="button"
                  key={pairKey(item)}
                  className="chip"
                  aria-pressed={item === pair}
                  onClick={() => {
                    choose(pairKey(item));
                    setSwapped(false);
                  }}
                >
                  {people.get(item.left)?.data.name} and {people.get(item.right)?.data.name}
                </button>
              ))}
          </div>
          {pair && left && right && (
            <Pair
              key={pairKey(pair)}
              primary={swapped ? right : left}
              secondary={swapped ? left : right}
              reasons={pair.reasons}
              swap={() => setSwapped(!swapped)}
              distinct={() => distinct(pair)}
              merged={() => {
                setSwapped(false);
                refresh();
              }}
              open={open}
            />
          )}
        </>
      )}
    </>
  );
}
