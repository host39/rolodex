import { IconButton } from "@web/components/Controls";
import { Avatar, ContactActions, Labels, StarButton } from "@web/components/Person";
import { dayOf, entry, job, monthOf, shortDate } from "@web/format";
import type { Column, Preferences } from "@web/preferences";
import type { Contact, Link } from "@web/types";
import { Archive, Pencil, UsersRound } from "lucide-react";
import { Fragment, type ReactNode } from "react";

export interface DirectoryProps {
  contacts: Contact[];
  linksOf: (id: string) => Link[];
  preferences: Preferences;
  /** The heading when filters are on. Without one, starred contacts can come first. */
  heading?: string;
  cursor: string;
  selected: string[];
  toggleSelected: (id: string) => void;
  open: (id: string) => void;
  edit: (id: string) => void;
  star: (contact: Contact) => void;
  archive: (contact: Contact) => void;
}

const lastName = (name: string) => name.split(/\s+/).at(-1) ?? name;

export function sortContacts(contacts: Contact[], { sort, descending }: Preferences) {
  // Coming Up runs in date order, whatever the order of names.
  if (contacts.some(({ upcoming }) => upcoming))
    return [...contacts].sort((a, b) =>
      (a.upcoming?.[0]?.date ?? "").localeCompare(b.upcoming?.[0]?.date ?? "")
    );
  if (sort === "Recently Added")
    return [...contacts].sort(
      (a, b) => Date.parse(b.added) - Date.parse(a.added) || a.data.name.localeCompare(b.data.name)
    );
  const key = ({ data }: Contact) =>
    sort === "Last Name" ? `${lastName(data.name)} ${data.name}` : data.name;
  return [...contacts].sort((a, b) => key(a).localeCompare(key(b)) * (descending ? -1 : 1));
}

/** The groups in the order the page shows them. */
export function groupContacts(contacts: Contact[], preferences: Preferences, heading?: string) {
  const ordered = sortContacts(contacts, preferences);
  if (heading) return [{ title: heading, contacts: ordered }];
  const starred = preferences.starredFirst ? ordered.filter(({ data }) => data.starred) : [];
  const rest = preferences.starredFirst ? ordered.filter(({ data }) => !data.starred) : ordered;
  return [
    { title: "Starred", contacts: starred },
    { title: "Everyone", contacts: rest, count: contacts.length },
  ].filter((group) => group.contacts.length);
}

function comingUp({ upcoming }: Contact) {
  const event = upcoming?.[0];
  if (!event) return "";
  return event.label.toLowerCase().includes("birthday") && event.years > 0
    ? `${event.label}, Turns ${event.years}`
    : event.label;
}

function Relation({ text }: { text?: string }) {
  if (!text) return null;
  return (
    <span className="relation">
      <UsersRound />
      {text}
    </span>
  );
}

const WIDTHS: Record<Column, string> = {
  Phone: "1fr",
  Email: "1.4fr",
  Work: "1.3fr",
  Relationship: "1.25fr",
  Labels: "1fr",
  "Where Met": "1fr",
  Birthday: "0.7fr",
};

function cell(column: Column, contact: Contact, links: Link[]): ReactNode {
  const { data } = contact;
  const birthday = entry(data.dates, "Birthday");
  switch (column) {
    case "Phone":
      return data.numbers?.[0];
    case "Email":
      return entry(data.custom, "Email");
    case "Work":
      return job(data);
    case "Relationship":
      return <Relation text={contact.upcoming ? comingUp(contact) : links[0]?.label} />;
    case "Labels":
      return <Labels data={data} />;
    case "Where Met":
      return data.met;
    case "Birthday":
      return birthday && shortDate(birthday);
  }
}

function Row(props: DirectoryProps & { contact: Contact; template: string; dated: boolean }) {
  const { contact, selected, preferences, template, dated } = props;
  const { id, data } = contact;
  const links = props.linksOf(id);
  const event = contact.upcoming?.[0];
  return (
    <article
      className={`person ${selected.includes(id) ? "selected" : ""} ${props.cursor === id ? "cursor" : ""}`}
      data-contact={id}
    >
      <input
        type="checkbox"
        aria-label={`Select ${data.name}`}
        checked={selected.includes(id)}
        onChange={() => props.toggleSelected(id)}
      />
      <button
        type="button"
        className="columns"
        style={{ gridTemplateColumns: template }}
        aria-label={`Open ${data.name}`}
        onClick={() => props.open(id)}
      >
        <Avatar name={data.name} contact={contact} />
        {dated && <span className="when">{event && shortDate(event.date)}</span>}
        <span className="name">
          {data.name}
          <small className="phone-only">
            {event ? comingUp(contact) : (links[0]?.label ?? job(data) ?? "")}
          </small>
        </span>
        {preferences.columns.map((column) => (
          <span key={column} className={`cell ${column === "Relationship" ? "strong" : ""}`}>
            {cell(column, contact, links)}
          </span>
        ))}
        {event && <span className="when phone-only">{shortDate(event.date)}</span>}
      </button>
      <div className="row-actions">
        <IconButton name={`Edit ${data.name}`} onClick={() => props.edit(id)}>
          <Pencil />
        </IconButton>
        <IconButton name={`Archive ${data.name}`} onClick={() => props.archive(contact)}>
          <Archive />
        </IconButton>
        <StarButton contact={contact} toggle={props.star} />
      </div>
    </article>
  );
}

function Card(props: DirectoryProps & { contact: Contact }) {
  const { contact, selected } = props;
  const { id, data } = contact;
  const relation = contact.upcoming ? comingUp(contact) : props.linksOf(id)[0]?.label;
  return (
    <article
      className={`panel card ${selected.includes(id) ? "selected" : ""} ${props.cursor === id ? "cursor" : ""}`}
      data-contact={id}
    >
      <input
        type="checkbox"
        aria-label={`Select ${data.name}`}
        checked={selected.includes(id)}
        onChange={() => props.toggleSelected(id)}
      />
      <StarButton contact={contact} toggle={props.star} />
      <button
        type="button"
        className="card-body"
        aria-label={`Open ${data.name}`}
        onClick={() => props.open(id)}
      >
        <Avatar name={data.name} contact={contact} size={72} />
        <h3>{data.name}</h3>
        <small className="desktop-only">{job(data)}</small>
        <Relation text={relation} />
        <Labels data={data} />
      </button>
      <ContactActions data={data} compact />
    </article>
  );
}

/** What a new heading in the phone's list stands for. */
const section = ({ added, data }: Contact, { sort }: Preferences) =>
  sort === "Recently Added"
    ? `Added ${monthOf(dayOf(added))}`
    : (sort === "Last Name" ? lastName(data.name) : data.name)[0]?.toUpperCase();

export function Directory(props: DirectoryProps) {
  const { contacts, preferences, heading } = props;
  const groups = groupContacts(contacts, preferences, heading);
  if (preferences.view === "Cards")
    return (
      <section className="cards">
        {groups.map(({ title, contacts: members }) => (
          <Fragment key={title}>
            <h4>{title}</h4>
            <div className="deck">
              {members.map((contact) => (
                <Card key={contact.id} {...props} contact={contact} />
              ))}
            </div>
          </Fragment>
        ))}
      </section>
    );

  const dated = contacts.some(({ upcoming }) => upcoming);
  const { columns } = preferences;
  const template = [
    "36px",
    ...(dated ? ["64px"] : []),
    "minmax(120px, 1.25fr)",
    ...columns.map((column) => `minmax(0, ${WIDTHS[column]})`),
  ].join(" ");
  return (
    <section className="list">
      <div className="columns headings" style={{ gridTemplateColumns: template }}>
        <span />
        {dated && <span>Date</span>}
        <span>Name</span>
        {columns.map((column) => (
          <span key={column}>{dated && column === "Relationship" ? "What" : column}</span>
        ))}
      </div>
      {groups.map(({ title, contacts: members, count }) => (
        <Fragment key={title}>
          <h4 className={title === "Everyone" ? "desktop-only" : ""}>
            {title}
            {count !== undefined && ` · ${count.toLocaleString("en")}`}
          </h4>
          {members.map((contact, index) => {
            const heading = section(contact, preferences);
            const starts =
              title === "Everyone" &&
              (!index || heading !== section(members[index - 1], preferences));
            return (
              <Fragment key={contact.id}>
                {starts && <h4 className="letter phone-only">{heading}</h4>}
                <Row {...props} contact={contact} template={template} dated={dated} />
              </Fragment>
            );
          })}
        </Fragment>
      ))}
    </section>
  );
}
