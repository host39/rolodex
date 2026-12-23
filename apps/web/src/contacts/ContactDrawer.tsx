import { files } from "@web/api";
import { CloseButton, Failure, IconButton, Popover, Tabs, Toggle } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { useStep } from "@web/components/Form";
import { Avatar, ContactActions, Labels, StarButton } from "@web/components/Person";
import { RelationshipGraph } from "@web/contacts/RelationshipGraph";
import { dayOf, entryKey, firstName, job, longDate, possessive } from "@web/format";
import { saveFile } from "@web/shell";
import type { Changes, Contact, Link } from "@web/types";
import {
  Archive,
  Briefcase,
  Cake,
  Ellipsis,
  Gift,
  Globe,
  Heart,
  type LucideIcon,
  Mail,
  MapPin,
  Paperclip,
  Pencil,
  Phone,
  Plus,
  Tag,
  Unlink,
  UserPlus,
  UsersRound,
  X,
} from "lucide-react";
import type { ReactNode } from "react";

export const CONTACT_TABS = ["Overview", "Relationships", "Notes and Files"] as const;
export type ContactTab = (typeof CONTACT_TABS)[number];

interface Fact {
  Icon: LucideIcon;
  label: string;
  text: ReactNode;
}

function Facts({ title, facts }: { title: string; facts: Fact[] }) {
  const known = facts.filter(({ text }) => text);
  if (!known.length) return null;
  return (
    <>
      <h4>{title}</h4>
      <dl className="facts">
        {known.map(({ Icon, label, text }, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: a contact can hold the same value twice
          <div key={`${label}-${index}`} className="fact">
            <Icon />
            <div>
              <dd>{text}</dd>
              <dt>{label}</dt>
            </div>
          </div>
        ))}
      </dl>
    </>
  );
}

function hostname(url: string) {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

const NAMED_FIELDS = ["Email", "City", "First Met", "Gift Ideas"];

function Overview({
  contact,
  links,
  update,
}: {
  contact: Contact;
  links: Link[];
  update: (changes: Changes) => void;
}) {
  const { data } = contact;
  const custom = { ...data.custom };
  const take = (name: string) => {
    const key = entryKey(custom, name);
    const value = key === undefined ? undefined : custom[key];
    if (key !== undefined) delete custom[key];
    return value;
  };
  const [email, city, firstMet, gifts] = NAMED_FIELDS.map(take);
  return (
    <>
      <Facts
        title="Contact"
        facts={[
          ...(data.numbers ?? []).map((text) => ({ Icon: Phone, label: "Phone", text })),
          { Icon: Mail, label: "Email", text: email },
          { Icon: MapPin, label: "City", text: city },
          ...(data.profiles ?? []).map((url) => ({
            Icon: Globe,
            label: "Profile Link",
            text: (
              <a href={url} target="_blank" rel="noreferrer">
                {hostname(url)}
              </a>
            ),
          })),
        ]}
      />
      <Facts
        title={`How You Know ${firstName(data)}`}
        facts={[
          {
            Icon: UsersRound,
            label: "Where Met",
            text: [data.met, firstMet].filter(Boolean).join(", "),
          },
          ...links.map(({ label }) => ({ Icon: Heart, label: "Relationship", text: label })),
        ]}
      />
      <Facts
        title="About"
        facts={[
          ...Object.entries(data.dates ?? {}).map(([label, value]) => ({
            Icon: Cake,
            label,
            text: longDate(value),
          })),
          { Icon: Gift, label: "Gift Ideas", text: gifts },
          { Icon: Heart, label: "Likes", text: data.likes?.join(", ") },
          { Icon: X, label: "Dislikes", text: data.dislikes?.join(", ") },
          ...Object.entries(custom).map(([label, text]) => ({ Icon: Briefcase, label, text })),
        ]}
      />
      <Toggle
        className="boxed"
        label="Phone Sync"
        description="Name, Numbers and Best Photo Go to Your Phone"
        value={Boolean(data.phone_sync)}
        toggle={(phone_sync) => update({ phone_sync })}
      />
      <p>
        Added {longDate(dayOf(contact.added))} · Last Edited {longDate(dayOf(contact.edited))}
      </p>
    </>
  );
}

function Relationships({
  contact,
  links,
  people,
  open,
  add,
  unlink,
}: {
  contact: Contact;
  links: Link[];
  people: Map<string, Contact>;
  open: (id: string) => void;
  add: () => void;
  unlink: (link: Link) => void;
}) {
  return (
    <>
      {links.length > 0 && <RelationshipGraph {...{ contact, links, people, open }} />}
      <div className="row section-title">
        <h4 className="grow">{links.length === 1 ? "1 Person" : `${links.length} People`}</h4>
        <button type="button" className="button" onClick={add}>
          <Plus />
          Add Relationship
        </button>
      </div>
      {links.map((link) => (
        <div className="row linked" key={`${link.owner}-${link.index}`}>
          <Avatar name={link.name} contact={link.id ? people.get(link.id) : undefined} size={34} />
          <span className="grow">
            <strong>{link.name}</strong>
            <small>
              {possessive(firstName(contact.data))} {link.type}
            </small>
          </span>
          {link.id ? (
            <button
              type="button"
              className="button quiet"
              aria-label={`Open ${link.name}`}
              onClick={() => link.id && open(link.id)}
            >
              Open
            </button>
          ) : (
            <span className="labels">
              <span>Name Only</span>
            </span>
          )}
          <IconButton name={`Remove ${link.name}`} onClick={() => unlink(link)}>
            <Unlink />
          </IconButton>
        </div>
      ))}
    </>
  );
}

const size = (bytes: number) =>
  bytes < 1024 * 1024 ? `${Math.ceil(bytes / 1024)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

function NotesAndFiles({ contact }: { contact: Contact }) {
  const { notes, photos = [], attachments = [] } = contact.data;
  const stored = [...photos, ...attachments];
  const { busy, error, run } = useStep();
  return (
    <>
      <h4>Notes</h4>
      <p className="notes">{notes ?? "No Notes Yet"}</p>
      <h4>Files</h4>
      {!stored.length && <p>No Files Yet</p>}
      <Failure text={error} />
      {stored.map((file) => (
        <button
          type="button"
          key={file.id}
          className="menu-item"
          aria-label={`Download ${file.name}`}
          disabled={busy}
          onClick={() => run(async () => saveFile(file.name, await files.read(file.id)))}
        >
          <Paperclip />
          <span className="grow">{file.name}</span>
          <small>{size(file.size)}</small>
        </button>
      ))}
    </>
  );
}

export function ContactDrawer({
  contact,
  links,
  people,
  tab,
  error,
  changeTab,
  close,
  open,
  edit,
  star,
  update,
  archive,
  addLabel,
  addRelationship,
  unlink,
}: {
  contact: Contact;
  links: Link[];
  people: Map<string, Contact>;
  tab: ContactTab;
  error: string;
  changeTab: (tab: ContactTab) => void;
  close: () => void;
  open: (id: string) => void;
  edit: () => void;
  star: (contact: Contact) => void;
  update: (changes: Changes) => void;
  archive: () => void;
  addLabel: () => void;
  addRelationship: () => void;
  unlink: (link: Link) => void;
}) {
  const { data } = contact;
  const stored = (data.photos?.length ?? 0) + (data.attachments?.length ?? 0);
  const notes = stored + Number(Boolean(data.notes));
  return (
    <Dialog kind="drawer" title={data.name} close={close}>
      <header>
        <CloseButton close={close} />
        <span className="grow" />
        <StarButton contact={contact} toggle={star} />
        <button type="button" className="button ink" onClick={edit}>
          <Pencil />
          Edit
        </button>
        <Popover
          className="menu"
          button={(props) => (
            <IconButton name="More Actions" {...props}>
              <Ellipsis />
            </IconButton>
          )}
        >
          {(hide) =>
            (
              [
                ["Add Label", Tag, addLabel],
                ["Add Relationship", UserPlus, addRelationship],
                ["Archive", Archive, archive],
              ] as [string, LucideIcon, () => void][]
            ).map(([name, Icon, action]) => (
              <button
                type="button"
                key={name}
                className={`menu-item ${name === "Archive" ? "danger" : ""}`}
                onClick={() => {
                  hide();
                  action();
                }}
              >
                <Icon />
                {name}
              </button>
            ))
          }
        </Popover>
      </header>
      <div className="drawer-body">
        <div className="intro">
          <Avatar name={data.name} contact={contact} size={88} />
          <div>
            <h1>{data.name}</h1>
            <p>{job(data, " at ")}</p>
            <Labels data={data} />
          </div>
        </div>
        <ContactActions data={data} />
        <Tabs
          options={CONTACT_TABS}
          value={tab}
          change={changeTab}
          counts={{
            Relationships: links.length || undefined,
            "Notes and Files": notes || undefined,
          }}
        />
        <Failure text={error} />
        {tab === "Overview" && <Overview {...{ contact, links, update }} />}
        {tab === "Relationships" && (
          <Relationships {...{ contact, links, people, open, unlink }} add={addRelationship} />
        )}
        {tab === "Notes and Files" && <NotesAndFiles contact={contact} />}
      </div>
    </Dialog>
  );
}
