import { keys } from "@web/api";
import { assistant, hasAssistant, SHAREABLE, type Shared } from "@web/assistant";
import { Failure, IconButton, Segmented, Toggle } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import type { Question } from "@web/dialogs/Confirm";
import { Account } from "@web/pages/Account";
import { People } from "@web/pages/People";
import { phonebook } from "@web/phonebook";
import {
  ACCENTS,
  COLUMNS,
  type Preferences,
  type SetPreference,
  SORTS,
  THEMES,
  VIEWS,
} from "@web/preferences";
import { inApp, onAndroid, secretStore } from "@web/shell";
import type { Changes, Contact } from "@web/types";
import { message, useRead, type Vault } from "@web/vault";
import { ArrowLeft, Check, Pencil, Plus, X } from "lucide-react";
import { type ReactNode, useState } from "react";

const SECTIONS = [
  "General",
  "Fields and Labels",
  "Phone Sync",
  "Account and Encryption",
  "People",
  "Assistant",
] as const;

export function Setting({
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
      <Setting name="Birthday Reminders" description="At the Top of Your Contacts">
        <select
          aria-label="Birthday Reminders"
          value={preferences.birthdayReminders}
          onChange={({ target }) => {
            set("birthdayReminders", Number(target.value));
            set("remindedOn", "");
          }}
        >
          <option value={-1}>Off</option>
          <option value={0}>On the Day</option>
          <option value={1}>1 Day Before</option>
          <option value={3}>3 Days Before</option>
          <option value={7}>7 Days Before</option>
        </select>
      </Setting>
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
      await vault.updateEach(
        using,
        (contact) => renamed(contact, kind, from, to),
        () => setDone((count) => count + 1)
      );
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

function ThisPhone() {
  const { result } = useRead(phonebook.state);
  const [allowed, setAllowed] = useState(false);
  async function allow() {
    setAllowed(await phonebook.allow());
    phonebook.update();
  }
  const isOn = allowed || result === "allowed";
  return (
    <Setting
      name="This Phone"
      description={isOn ? "Rolodex May Write Contacts" : "Rolodex May Not Write Contacts"}
    >
      {result && !isOn && (
        <button type="button" className="button" onClick={allow}>
          Allow
        </button>
      )}
    </Setting>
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
      <p>
        Contacts With Phone Sync On Go to the Phone's Own Contacts, So Calls and Messages Show Who
        It Is. Other Apps With Access to Contacts Can Read Them There.
      </p>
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
      {onAndroid ? (
        <ThisPhone />
      ) : (
        <Setting name="Your Phone" description="The Rolodex App for Android Puts Them on It" />
      )}
    </>
  );
}

const LOCK_CHOICES = [5, 15, 30, 60];

function LockAfter({ preferences, set }: { preferences: Preferences; set: SetPreference }) {
  return (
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
  );
}

/** Whether an installed app opens without a password. */
function KeepUnlocked() {
  const [on, setOn] = useState(secretStore.isUsed);
  async function toggle(next: boolean) {
    if (next) await keys.keepUnlocked(true);
    else await secretStore.forget(true);
    setOn(secretStore.isUsed());
  }
  return (
    <Toggle
      label={
        onAndroid ? "Unlock With Fingerprint or Screen Lock" : "Stay Unlocked on This Computer"
      }
      description={
        onAndroid
          ? "The Phone's Secure Hardware Protects the Key. Needs a Screen Lock."
          : "The Key Is Kept in the Password Store of This Computer Until You Lock Rolodex"
      }
      value={on}
      toggle={toggle}
    />
  );
}

/** Most people that an assistant can know. */
const MAX_SHARED = 25;
const FOUND = 8;

function SharedContacts({
  vault,
  chosen,
  choose,
}: {
  vault: Vault;
  chosen: string[];
  choose: (contacts: string[]) => void;
}) {
  const [text, setText] = useState("");
  const typed = text.trim().toLowerCase();
  const isFull = chosen.length >= MAX_SHARED;
  const found = vault.records.filter(
    ({ id, data }) => typed && !chosen.includes(id) && data.name.toLowerCase().includes(typed)
  );
  return (
    <div className="setting stacked">
      <span>
        Contacts It Can Read
        <small>
          {chosen.length} of {MAX_SHARED} at Most
        </small>
      </span>
      <div className="wrap">
        {chosen.map((id) => {
          const name = vault.people.get(id)?.data.name;
          return (
            name && (
              <button
                type="button"
                key={id}
                className="chip"
                aria-pressed="true"
                aria-label={`Stop Sharing ${name}`}
                onClick={() => choose(chosen.filter((other) => other !== id))}
              >
                {name}
                <X />
              </button>
            )
          );
        })}
      </div>
      {!isFull && (
        <label className="field">
          Add a Contact
          <input value={text} onChange={({ target }) => setText(target.value)} />
        </label>
      )}
      <div className="wrap">
        {found.slice(0, FOUND).map(({ id, data }) => (
          <button
            type="button"
            key={id}
            className="chip"
            aria-label={`Share ${data.name}`}
            onClick={() => {
              choose([...chosen, id]);
              setText("");
            }}
          >
            <Plus />
            {data.name}
          </button>
        ))}
      </div>
    </div>
  );
}

function Assistant({ vault }: { vault: Vault }) {
  const [shared, setShared] = useState(assistant.shared);
  function change(changes: Partial<Shared>) {
    const next = { ...shared, ...changes };
    assistant.share(next);
    setShared(next);
  }
  const { contacts, fields } = shared;
  return (
    <>
      <p>
        An Assistant on Your Computer Reads What You Choose Here, While Rolodex Is Open and
        Unlocked. The Company Behind the Assistant Can Read All of It.
      </p>
      {hasAssistant ? (
        <>
          <SharedContacts
            {...{ vault, chosen: contacts, choose: (contacts) => change({ contacts }) }}
          />
          <div className="setting stacked">
            <span>
              Fields It Can Read
              <small>Custom Fields Can Hold Anything, So Look Before You Share Them</small>
            </span>
            <div className="wrap">
              {Object.entries(SHAREABLE).map(([field, label]) => {
                const on = fields.includes(field);
                return (
                  <button
                    type="button"
                    key={field}
                    className="chip"
                    aria-pressed={on}
                    onClick={() =>
                      change({
                        fields: on ? fields.filter((other) => other !== field) : [...fields, field],
                      })
                    }
                  >
                    {on && <Check />}
                    {label}
                  </button>
                );
              })}
            </div>
          </div>
          <Setting name="Connect It" description="Add This Command as an MCP Server">
            <code>rolodex mcp</code>
          </Setting>
        </>
      ) : (
        <Setting
          name="Your Computer"
          description="The Rolodex App for Linux Connects an Assistant. You Choose There."
        />
      )}
      <Setting name="Notes, Relationships, Photos and Files">
        <small>Never Shared</small>
      </Setting>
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
  askSignOut,
  isAdministrator,
}: {
  vault: Vault;
  preferences: Preferences;
  set: SetPreference;
  ask: (question: Question) => void;
  back: () => void;
  showSynced: () => void;
  askSignOut: () => void;
  isAdministrator: boolean;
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
          {SECTIONS.filter((name) => name !== "People" || isAdministrator).map((name) => (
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
          {section === "Account and Encryption" && (
            <Account {...{ ask, askSignOut }}>
              <LockAfter {...{ preferences, set }} />
              {inApp && <KeepUnlocked />}
            </Account>
          )}
          {section === "People" && <People ask={ask} />}
          {section === "Assistant" && <Assistant vault={vault} />}
        </section>
      </div>
    </main>
  );
}
