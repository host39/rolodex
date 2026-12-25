import { files } from "@web/api";
import { Failure, IconButton, Toggle } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { Avatar } from "@web/components/Person";
import { Photo } from "@web/components/Photo";
import {
  changesOf,
  type Draft,
  type NAMED_FIELDS,
  type Pair,
  pair,
  toDraft,
} from "@web/contacts/draft";
import { LabelPicker } from "@web/contacts/LabelPicker";
import { AddRelationship } from "@web/dialogs/AddRelationship";
import { ChoosePhoto } from "@web/dialogs/ChoosePhoto";
import { firstName } from "@web/format";
import type { Changes, Contact, Overview } from "@web/types";
import { message } from "@web/vault";
import { ImagePlus, Paperclip, Plus, Trash2, X } from "lucide-react";
import { type Dispatch, type SetStateAction, useId, useState } from "react";

const EXTRAS = [
  "City",
  "First Met",
  "Birthday",
  "Date",
  "Gift Ideas",
  "Profile Link",
  "Likes",
  "Dislikes",
  "Notes",
  "Custom Field",
  "File",
] as const;
type Extra = (typeof EXTRAS)[number];
type SetDraft = Dispatch<SetStateAction<Draft>>;

function Field({
  label,
  value,
  change,
  type = "text",
  lines,
  ...props
}: {
  label: string;
  value: string;
  change: (value: string) => void;
  type?: string;
  lines?: number;
  required?: boolean;
  autoFocus?: boolean;
  placeholder?: string;
}) {
  const id = useId();
  const shared = {
    id,
    value,
    onChange: ({ target }: { target: { value: string } }) => change(target.value),
    ...props,
  };
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      {lines ? <textarea rows={lines} {...shared} /> : <input type={type} {...shared} />}
    </div>
  );
}

function Pairs({
  title,
  type,
  items,
  change,
}: {
  title: string;
  type: "text" | "date";
  items: Pair[];
  change: (items: Pair[]) => void;
}) {
  const edit = (id: number, part: Partial<Pair>) =>
    change(items.map((item) => (item.id === id ? { ...item, ...part } : item)));
  return items.map(({ id, name, value }) => (
    <div className="row pair" key={id}>
      <Field
        label={`${title} Name`}
        value={name}
        autoFocus={!name}
        change={(text) => edit(id, { name: text })}
      />
      <Field
        label={type === "date" ? "Day" : "Value"}
        type={type}
        value={value}
        change={(text) => edit(id, { value: text })}
      />
      <IconButton
        name={`Remove ${name || title}`}
        onClick={() => change(items.filter((item) => item.id !== id))}
      >
        <Trash2 />
      </IconButton>
    </div>
  ));
}

const texts = (items: string[], index: number, value: string) =>
  items.map((item, position) => (position === index ? value : item));

/** The sections a contact fills already, plus the ones the owner opened. */
function shownExtras(draft: Draft, opened: Extra[]) {
  const filled: Record<Extra, boolean> = {
    City: Boolean(draft.named.City),
    "First Met": Boolean(draft.named["First Met"]),
    Birthday: false,
    Date: draft.dates.length > 0,
    "Gift Ideas": Boolean(draft.named["Gift Ideas"]),
    "Profile Link": draft.profiles.length > 0,
    Likes: Boolean(draft.likes),
    Dislikes: Boolean(draft.dislikes),
    Notes: Boolean(draft.notes),
    "Custom Field": draft.custom.length > 0,
    File: draft.attachments.length > 0,
  };
  return new Set(EXTRAS.filter((extra) => filled[extra] || opened.includes(extra)));
}

const REPEATABLE = new Set<Extra>(["Date", "Profile Link", "Custom Field", "File"]);

function ExtraFields({
  draft,
  setDraft,
  attach,
}: {
  draft: Draft;
  setDraft: SetDraft;
  attach: (file: File) => void;
}) {
  const [opened, setOpened] = useState<Extra[]>([]);
  const shown = shownExtras(draft, opened);
  const set = (part: Partial<Draft>) => setDraft((current) => ({ ...current, ...part }));
  const named = (name: (typeof NAMED_FIELDS)[number]) => (
    <Field
      label={name}
      value={draft.named[name]}
      change={(value) => set({ named: { ...draft.named, [name]: value } })}
    />
  );
  const hasBirthday = draft.dates.some(({ name }) => name.trim().toLowerCase() === "birthday");
  const available = EXTRAS.filter((extra) =>
    extra === "Birthday" ? !hasBirthday : REPEATABLE.has(extra) || !shown.has(extra)
  );
  function reveal(extra: Extra) {
    if (extra === "Birthday") set({ dates: [pair("Birthday"), ...draft.dates] });
    else if (extra === "Date") set({ dates: [...draft.dates, pair()] });
    else if (extra === "Custom Field") set({ custom: [...draft.custom, pair()] });
    else if (extra === "Profile Link") set({ profiles: [...draft.profiles, "https://"] });
    else setOpened([...opened, extra]);
  }
  return (
    <>
      <div className="grid">
        {shown.has("City") && named("City")}
        {shown.has("First Met") && named("First Met")}
        {shown.has("Gift Ideas") && named("Gift Ideas")}
      </div>
      <Pairs title="Date" type="date" items={draft.dates} change={(dates) => set({ dates })} />
      <div className="grid">
        {shown.has("Likes") && (
          <Field
            label="Likes, One per Line"
            lines={2}
            value={draft.likes}
            change={(likes) => set({ likes })}
          />
        )}
        {shown.has("Dislikes") && (
          <Field
            label="Dislikes, One per Line"
            lines={2}
            value={draft.dislikes}
            change={(dislikes) => set({ dislikes })}
          />
        )}
      </div>
      {draft.profiles.map((url, index) => (
        <Field
          // biome-ignore lint/suspicious/noArrayIndexKey: the position is what identifies a line
          key={index}
          label="Profile Link"
          type="url"
          value={url}
          change={(value) => set({ profiles: texts(draft.profiles, index, value) })}
        />
      ))}
      <Pairs
        title="Custom Field"
        type="text"
        items={draft.custom}
        change={(custom) => set({ custom })}
      />
      {shown.has("Notes") && (
        <Field label="Notes" lines={4} value={draft.notes} change={(notes) => set({ notes })} />
      )}
      {draft.attachments.map((file) => (
        <div className="row file" key={file.id}>
          <Paperclip />
          <span className="grow">{file.name}</span>
          <IconButton
            name={`Remove ${file.name}`}
            onClick={() => set({ attachments: draft.attachments.filter((item) => item !== file) })}
          >
            <Trash2 />
          </IconButton>
        </div>
      ))}
      <div className="wrap extras">
        {available.map((extra) =>
          extra === "File" ? (
            <label key={extra} className="chip file-chip">
              <Plus />
              File
              <input
                type="file"
                aria-label="Attach a File"
                onChange={({ target }) => {
                  const file = target.files?.[0];
                  target.value = "";
                  if (file) attach(file);
                }}
              />
            </label>
          ) : (
            <button type="button" key={extra} className="chip" onClick={() => reveal(extra)}>
              <Plus />
              {extra}
            </button>
          )
        )}
      </div>
    </>
  );
}

export function ContactEditor({
  contact,
  overview,
  syncNew,
  save,
  close,
}: {
  contact?: Contact;
  overview: Overview;
  syncNew: boolean;
  save: (changes: Changes) => Promise<void>;
  close: () => void;
}) {
  const original = contact?.data ?? {};
  const [draft, setDraft] = useState(() => ({
    ...toDraft(original),
    phoneSync: contact ? Boolean(contact.data.phone_sync) : syncNew,
  }));
  const [extra, setExtra] = useState(Boolean(contact));
  const [popup, setPopup] = useState<"" | "photo" | "relationship">("");
  const [working, setWorking] = useState("");
  const busy = Boolean(working);
  const [error, setError] = useState("");
  const set = (part: Partial<Draft>) => setDraft((current) => ({ ...current, ...part }));

  async function run(status: string, action: () => Promise<void>) {
    if (busy) return;
    setWorking(status);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setWorking("");
    }
  }
  const submit = () =>
    run("Saving…", async () => {
      const changes = changesOf(draft, original);
      if (contact && !Object.keys(changes).length) close();
      else await save(changes);
    });
  const attach = (file: File) =>
    run("Uploading…", async () => {
      const item = await files.saveAttachment(file);
      setDraft((current) => ({ ...current, attachments: [...current.attachments, item] }));
    });

  const title = contact ? `Edit ${contact.data.name}` : "New Contact";
  const photo = draft.photos[0];
  const photoButton = (
    <button
      type="button"
      className="photo-button"
      aria-label="Choose Photo"
      onClick={() => setPopup("photo")}
    >
      {photo ? <Photo id={photo.preview ?? photo.id} /> : <ImagePlus />}
    </button>
  );
  const names = (
    <div className="grid grow">
      <Field label="First Name" value={draft.first} required change={(first) => set({ first })} />
      <Field label="Last Name" value={draft.last} change={(last) => set({ last })} />
    </div>
  );
  const phones = draft.numbers.map((number, index) => (
    <Field
      // biome-ignore lint/suspicious/noArrayIndexKey: the position is what identifies a line
      key={index}
      label={index ? `Phone ${index + 1}` : "Phone"}
      type="tel"
      value={number}
      change={(value) => set({ numbers: texts(draft.numbers, index, value) })}
    />
  ));
  const email = (
    <Field
      label="Email"
      type="email"
      value={draft.named.Email}
      change={(value) => set({ named: { ...draft.named, Email: value } })}
    />
  );
  const company = (
    <Field label="Company" value={draft.company} change={(value) => set({ company: value })} />
  );
  const met = <Field label="Where Met" value={draft.met} change={(value) => set({ met: value })} />;
  const jobTitle = (
    <Field label="Job Title" value={draft.title} change={(value) => set({ title: value })} />
  );
  const labels = (
    <LabelPicker tags={draft.tags} known={overview.facets.tag} change={(tags) => set({ tags })} />
  );
  const morePhones = (
    <div className="wrap extras">
      <button
        type="button"
        className="chip"
        onClick={() => set({ numbers: [...draft.numbers, ""] })}
      >
        <Plus />
        Phone
      </button>
    </div>
  );

  return (
    <Dialog title={title} kind={contact ? "drawer" : "full"} close={close} busy={busy}>
      <form
        className="editor"
        onSubmit={(event) => {
          event.preventDefault();
          event.stopPropagation();
          submit();
        }}
      >
        {contact && (
          <header>
            <Avatar name={contact.data.name} contact={contact} size={40} />
            <h2 className="grow">{title}</h2>
            <button type="button" className="button quiet" disabled={busy} onClick={close}>
              Cancel
            </button>
            <button type="submit" className="button accent" disabled={busy}>
              Save
            </button>
          </header>
        )}
        <fieldset disabled={busy} className={contact ? "drawer-body" : ""}>
          {busy && <p role="status">{working}</p>}
          <Failure text={error} />
          {contact ? (
            <>
              <h4>Name and Work</h4>
              <div className="row name-row">
                {photoButton}
                {names}
              </div>
              <div className="grid">
                {company}
                {jobTitle}
              </div>
              <h4>Contact</h4>
              <div className="grid">
                {phones}
                {email}
              </div>
              {morePhones}
              <h4>How You Know {firstName(contact.data)}</h4>
              {met}
              <h4>Labels</h4>
              {labels}
              <h4>About</h4>
              <ExtraFields {...{ draft, setDraft, attach }} />
            </>
          ) : (
            <>
              <div className="row name-row">
                {photoButton}
                {names}
              </div>
              <div className="grid">
                {phones}
                {email}
                {company}
                {met}
              </div>
              <div className="field">
                Relationship
                {draft.relationships.map((link, index) => (
                  <button
                    type="button"
                    // biome-ignore lint/suspicious/noArrayIndexKey: links have no identity of their own
                    key={index}
                    className="chip small"
                    aria-label="Remove Relationship"
                    onClick={() =>
                      set({
                        relationships: draft.relationships.filter((_, item) => item !== index),
                      })
                    }
                  >
                    {link.type}:{" "}
                    {"name" in link
                      ? link.name
                      : overview.records.find(({ id }) => id === link.id)?.data.name}
                    <X />
                  </button>
                ))}
                <button
                  type="button"
                  className="input-button"
                  onClick={() => setPopup("relationship")}
                >
                  <Plus />
                  Add Relationship
                </button>
              </div>
              <div className="row labels-row">
                <div className="grow">{labels}</div>
                <Toggle
                  className="inline"
                  label="Phone Sync"
                  value={draft.phoneSync}
                  toggle={(phoneSync) => set({ phoneSync })}
                />
              </div>
              {extra && (
                <>
                  <div className="grid">{jobTitle}</div>
                  {morePhones}
                  <ExtraFields {...{ draft, setDraft, attach }} />
                </>
              )}
            </>
          )}
        </fieldset>
        {!contact && (
          <footer>
            <button type="button" className="button quiet" onClick={() => setExtra(!extra)}>
              {extra ? "Fewer Fields" : "More Fields"}
            </button>
            <span className="grow" />
            <button type="button" className="button quiet" disabled={busy} onClick={close}>
              Cancel
            </button>
            <button type="submit" className="button accent" disabled={busy}>
              Save Contact
            </button>
          </footer>
        )}
      </form>
      {popup === "photo" && (
        <ChoosePhoto
          photos={draft.photos}
          change={(photos) => set({ photos })}
          close={() => setPopup("")}
        />
      )}
      {popup === "relationship" && (
        <AddRelationship
          person={draft.first || "This Contact"}
          people={overview.records}
          add={async (link) => set({ relationships: [...draft.relationships, link] })}
          close={() => setPopup("")}
        />
      )}
    </Dialog>
  );
}
