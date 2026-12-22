import { LOCKED } from "@web/api";
import { Failure, IconButton, Segmented, Toggle } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import type { Question } from "@web/dialogs/Confirm";
import { onPhone, ask as phone } from "@web/phone";
import {
  ACCENTS,
  COLUMNS,
  type Preferences,
  type SetPreference,
  SORTS,
  THEMES,
  VIEWS,
} from "@web/preferences";
import type { Changes, Contact } from "@web/types";
import { message, type Vault } from "@web/vault";
import { ArrowLeft, Check, LockKeyhole, Pencil } from "lucide-react";
import { type ReactNode, useState } from "react";

const SECTIONS = ["General", "Fields and Labels", "Phone Sync", "Privacy and Assistant"] as const;

function Setting({
  name,
  description,
  children,
}: {
  name: string;
  description?: string;
  children?: ReactNode;
}) {
  return (
    <div className="setting">
      <span className="grow">
        {name}
        {description && <small>{description}</small>}
      </span>
      {children}
    </div>
  );
}

function General({ preferences, set }: { preferences: Preferences; set: SetPreference }) {
  const { columns } = preferences;
  return (
    <>
      <Setting name="Theme">
        <Segmented
          label="Theme"
          options={THEMES}
          value={preferences.theme}
          change={(theme) => set("theme", theme)}
        />
      </Setting>
      <Setting name="Accent Colour">
        <span className="swatches">
          {ACCENTS.map((accent) => (
            <button
              type="button"
              key={accent}
              data-accent={accent}
              aria-label={accent}
              title={accent}
              aria-pressed={accent === preferences.accent}
              onClick={() => set("accent", accent)}
            />
          ))}
        </span>
      </Setting>
      <Setting name="Open In">
        <Segmented
          label="Open In"
          options={VIEWS}
          value={preferences.view}
          change={(view) => set("view", view)}
        />
      </Setting>
      <Setting name="Sort By">
        <Segmented
          label="Sort By"
          options={SORTS}
          value={preferences.sort}
          change={(sort) => set("sort", sort)}
        />
      </Setting>
      <Toggle
        label="Starred at the Top"
        value={preferences.starredFirst}
        toggle={(on) => set("starredFirst", on)}
      />
      <div className="setting stacked">
        <span>
          List Columns
          <small>The List Is Your Main Page. Pick What It Shows.</small>
        </span>
        <div className="wrap">
          {COLUMNS.map((column) => {
            const on = columns.includes(column);
            return (
              <button
                type="button"
                key={column}
                className="chip"
                aria-pressed={on}
                onClick={() =>
                  set(
                    "columns",
                    COLUMNS.filter((item) => (item === column ? !on : columns.includes(item)))
                  )
                }
              >
                {on && <Check />}
                {column}
              </button>
            );
          })}
        </div>
      </div>
      <Toggle
        label="Show the Review Banner"
        description="Only When Something New Needs a Look"
        value={preferences.reviewBanner}
        toggle={(on) => set("reviewBanner", on)}
      />
    </>
  );
}

type Kind = "Field" | "Label";

/** The same change on every contact that uses a custom field or label. */
function renamed(contact: Contact, kind: Kind, from: string, to: string): Changes {
  const { custom = {}, tags = [] } = contact.data;
  if (kind === "Label")
    return { tags: [...new Set(tags.map((tag) => (tag.trim() === from ? to : tag)))] };
  return {
    custom: Object.fromEntries(
      Object.entries(custom).map(([key, value]) => [key.trim() === from ? to : key, value])
    ),
  };
}

function Rename({
  kind,
  from,
  vault,
  close,
}: {
  kind: Kind;
  from: string;
  vault: Vault;
  close: () => void;
}) {
  const [text, setText] = useState(from);
  const [done, setDone] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const names = ({ data }: Contact) =>
    (kind === "Label" ? (data.tags ?? []) : Object.keys(data.custom ?? {})).map((name) =>
      name.trim()
    );
  const using = vault.records.filter((contact) => names(contact).includes(from));

  async function submit() {
    const to = text.trim();
    if (!to || to === from) return close();
    if (kind === "Field" && using.some((contact) => names(contact).includes(to)))
      return setError(`Some of These Contacts Already Have ${to}`);
    setBusy(true);
    setError("");
    try {
      for (const contact of using) {
        await vault.update(contact, renamed(contact, kind, from, to));
        setDone((count) => count + 1);
      }
      close();
    } catch (reason) {
      setError(message(reason));
      setBusy(false);
      setDone(0);
    }
  }
  return (
    <Dialog title={`Rename ${kind}`} kind="small" close={() => busy || close()}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <label className="field">
          Name
          <input
            value={text}
            required
            maxLength={512}
            onChange={({ target }) => setText(target.value)}
          />
        </label>
        <p role="status">
          {busy
            ? `Saved ${done} of ${using.length}`
            : `Changes ${using.length === 1 ? "1 Contact" : `${using.length} Contacts`}`}
        </p>
        <Failure text={error} />
        <footer>
          <button type="button" className="button quiet" disabled={busy} onClick={close}>
            Cancel
          </button>
          <button type="submit" className="button accent" disabled={busy}>
            Rename
          </button>
        </footer>
      </form>
    </Dialog>
  );
}

function FieldsAndLabels({ vault }: { vault: Vault }) {
  const [rename, setRename] = useState<{ kind: Kind; from: string }>();
  const { facets, relationshipPairs } = vault;
  return (
    <>
      <h4>Custom Fields</h4>
      {facets.hasCustom.length ? (
        <table>
          <thead>
            <tr>
              <th>Field</th>
              <th>Contacts Using It</th>
              <th aria-label="Actions" />
            </tr>
          </thead>
          <tbody>
            {facets.hasCustom.map(({ value, count }) => (
              <tr key={value}>
                <td>
                  <strong>{value}</strong>
                </td>
                <td>{count.toLocaleString("en")}</td>
                <td className="actions-cell">
                  <IconButton
                    name={`Rename ${value}`}
                    onClick={() => setRename({ kind: "Field", from: value })}
                  >
                    <Pencil />
                  </IconButton>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p>Add a Custom Field on Any Contact and It Shows Up Here.</p>
      )}
      <h4>Relationship Types</h4>
      <div className="labels">
        {relationshipPairs.map(([one, other]) => (
          <span key={one}>
            <strong>{one}</strong> and {other}
          </span>
        ))}
      </div>
      <h4>Labels</h4>
      {facets.tag.length ? (
        <div className="wrap">
          {facets.tag.map(({ value, count }) => (
            <button
              type="button"
              key={value}
              className="chip small"
              aria-label={`Rename ${value}`}
              onClick={() => setRename({ kind: "Label", from: value })}
            >
              {value}
              <span className="value">{count}</span>
              <Pencil />
            </button>
          ))}
        </div>
      ) : (
        <p>Add a Label on Any Contact and It Shows Up Here.</p>
      )}
      {rename && <Rename {...rename} vault={vault} close={() => setRename(undefined)} />}
    </>
  );
}

function PhoneSync({
  vault,
  preferences,
  set,
  showSynced,
}: {
  vault: Vault;
  preferences: Preferences;
  set: SetPreference;
  showSynced: () => void;
}) {
  const count = vault.records.filter(({ data }) => data.phone_sync).length;
  return (
    <>
      <p>Only Contacts With Phone Sync On Reach Your Phone, So Caller ID Works Without Google.</p>
      {["Name", "Phone Numbers", "Best Photo"].map((name) => (
        <Setting key={name} name={name}>
          <small>Always Sent</small>
        </Setting>
      ))}
      <Setting name="Everything Else" description="Keeps Your Phone Contacts Minimal">
        <small>Never Sent</small>
      </Setting>
      <Setting name="Contacts With Phone Sync On">
        <strong>{count.toLocaleString("en")}</strong>
        <button type="button" className="button" disabled={!count} onClick={showSynced}>
          Show Them
        </button>
      </Setting>
      <Toggle
        label="Turn On for New Contacts"
        value={preferences.syncNewContacts}
        toggle={(on) => set("syncNewContacts", on)}
      />
      <Setting
        name="Your Phone"
        description="Run rolodex-phone on Your Computer, Then Sync the Address Book on Your Phone"
      />
    </>
  );
}

const LOCK_CHOICES = [5, 15, 30, 60];

function Privacy({
  preferences,
  set,
  ask,
}: {
  preferences: Preferences;
  set: SetPreference;
  ask: (question: Question) => void;
}) {
  const disconnect = () =>
    ask({
      title: "Disconnect This Phone?",
      text: "Your Contacts Stay on Your Server. You Need the Key File to Connect Again.",
      action: "Disconnect",
      run: async () => {
        await phone("forget", {});
        window.dispatchEvent(new Event(LOCKED));
      },
    });
  return (
    <>
      <p className="good">
        <LockKeyhole />
        Your Contacts Are End-to-End Encrypted. The Server Only Stores Locked Data.
      </p>
      {onPhone ? (
        <>
          <Setting
            name="Encryption Key"
            description="Sealed on This Phone by Your Screen Lock. Keep a Backup of the Key File, Because Nothing Else Opens Your Contacts."
          />
          <Setting
            name="This Phone"
            description="Disconnecting Removes the Key, the Token and Rolodex's Copy of Your Contacts"
          >
            <button type="button" className="button danger" onClick={disconnect}>
              Disconnect
            </button>
          </Setting>
        </>
      ) : (
        <>
          <Setting
            name="Encryption Key"
            description="A File on This Computer. Back It Up, Because Nothing Else Opens Your Contacts."
          />
          <Setting
            name="Unlock Code"
            description="New Each Time Rolodex Starts, Shown Where You Started It"
          />
        </>
      )}
      <Setting name="Lock After">
        <select
          aria-label="Lock After"
          value={preferences.lockAfter}
          onChange={({ target }) => set("lockAfter", Number(target.value))}
        >
          {LOCK_CHOICES.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes} Minutes Away
            </option>
          ))}
          <option value={0}>Only When I Lock It</option>
        </select>
      </Setting>
      <h4>Assistant</h4>
      <Setting
        name="What It Can Read"
        description="Only the Contacts and Fields You List When You Start the MCP Server"
      />
      <Setting
        name="What It Can Change"
        description="Nothing. It Suggests, and You Decide in Review."
      />
    </>
  );
}

export function Settings({
  vault,
  preferences,
  set,
  ask,
  back,
  showSynced,
}: {
  vault: Vault;
  preferences: Preferences;
  set: SetPreference;
  ask: (question: Question) => void;
  back: () => void;
  showSynced: () => void;
}) {
  const [section, setSection] = useState<(typeof SECTIONS)[number]>("General");
  return (
    <main className="page">
      <title>Rolodex | Settings</title>
      <button type="button" className="button quiet back" onClick={back}>
        <ArrowLeft />
        Contacts
      </button>
      <h1>Settings</h1>
      <div className="settings">
        <nav aria-label="Settings">
          {SECTIONS.map((name) => (
            <button
              type="button"
              key={name}
              aria-current={name === section ? "page" : undefined}
              onClick={() => setSection(name)}
            >
              {name}
            </button>
          ))}
        </nav>
        <section className="panel" aria-label={section}>
          <h2>{section}</h2>
          {section === "General" && <General {...{ preferences, set }} />}
          {section === "Fields and Labels" && <FieldsAndLabels vault={vault} />}
          {section === "Phone Sync" && <PhoneSync {...{ vault, preferences, set, showSynced }} />}
          {section === "Privacy and Assistant" && <Privacy {...{ preferences, set, ask }} />}
        </section>
      </div>
    </main>
  );
}
