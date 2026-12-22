import { duplicates, proposals } from "@web/api";
import { Failure, IconButton, Tabs } from "@web/components/Controls";
import { DropFile } from "@web/components/DropFile";
import { Avatar } from "@web/components/Person";
import { entry, fieldLabel, fieldText, job } from "@web/format";
import { readText } from "@web/media";
import type { Changes, Contact, ContactData, Duplicate, ProposalPreview } from "@web/types";
import { message, useRead } from "@web/vault";
import { ArrowLeftRight, Briefcase, type LucideIcon, Mail, Phone } from "lucide-react";
import { useCallback, useState } from "react";

const TABS = ["Suggestions", "Duplicates"] as const;
const MAX_PROPOSAL = 16 * 1024;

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
  pairs,
  people,
  open,
  distinct,
  refresh,
}: {
  pairs: Duplicate[];
  people: Map<string, Contact>;
  open: (id: string) => void;
  distinct: (pair: Duplicate) => void;
  refresh: () => void;
}) {
  const [tab, setTab] = useState<(typeof TABS)[number]>(
    pairs.length ? "Duplicates" : "Suggestions"
  );
  const [chosen, choose] = useState("");
  const [swapped, setSwapped] = useState(false);
  const pair = pairs.find((item) => pairKey(item) === chosen) ?? pairs[0];
  const [left, right] = pair ? [people.get(pair.left), people.get(pair.right)] : [];
  return (
    <>
      <Tabs options={TABS} value={tab} change={setTab} counts={{ Duplicates: pairs.length }} />
      {tab === "Suggestions" ? (
        <Suggestions refresh={refresh} />
      ) : (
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
