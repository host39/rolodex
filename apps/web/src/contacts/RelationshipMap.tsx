import { CloseButton } from "@web/components/Controls";
import { Avatar } from "@web/components/Person";
import { job } from "@web/format";
import type { Contact, Link } from "@web/types";
import { useState } from "react";

const MAX_GROUPS = 5;
const REST = "Others";

interface Node {
  contact: Contact;
  x: number;
  y: number;
}

/** Gives each label its own slice of the circle around the owner, as wide as its people need. */
function arrange(contacts: Contact[]) {
  const groups = new Map<string, Contact[]>();
  for (const contact of contacts) {
    const label = contact.data.tags?.[0] ?? REST;
    groups.set(label, [...(groups.get(label) ?? []), contact]);
  }
  const ranked = [...groups].sort(
    ([a, left], [b, right]) => Number(a === REST) - Number(b === REST) || right.length - left.length
  );
  const kept = ranked.slice(0, MAX_GROUPS);
  const rest = ranked.slice(MAX_GROUPS).flatMap(([, members]) => members);
  if (rest.length) {
    const others = kept.find(([label]) => label === REST);
    if (others) others[1] = [...others[1], ...rest];
    else kept.push([REST, rest]);
  }

  const nodes: Node[] = [];
  const captions: { label: string; x: number; y: number }[] = [];
  const slots = contacts.length + kept.length;
  let slot = 0;
  for (const [label, members] of kept) {
    const place = (offset: number, across: number, down: number) => {
      const angle = (2 * Math.PI * (slot + offset)) / slots - Math.PI;
      return { x: 50 + across * Math.cos(angle), y: 50 + down * Math.sin(angle) };
    };
    captions.push({ label, ...place(0.4, 44, 45) });
    members.forEach((contact, index) => {
      const near = members.length > 2 && index % 2 === 1;
      nodes.push({ contact, ...place(index + 1.4, near ? 25 : 41, near ? 24 : 39) });
    });
    slot += members.length + 1;
  }
  return { nodes, captions };
}

export function RelationshipMap({
  contacts,
  linksOf,
  open,
  phone,
}: {
  contacts: Contact[];
  linksOf: (id: string) => Link[];
  open: (id: string) => void;
  phone: boolean;
}) {
  const [page, setPage] = useState(0);
  const [selected, select] = useState("");
  const size = phone ? 9 : 20;
  // People with links come first, so the first page shows the connections.
  const ordered = [...contacts].sort(
    (a, b) => Number(linksOf(b.id).length > 0) - Number(linksOf(a.id).length > 0)
  );
  const pages = Math.max(1, Math.ceil(ordered.length / size));
  const shownPage = Math.min(page, pages - 1);
  const { nodes, captions } = arrange(ordered.slice(shownPage * size, (shownPage + 1) * size));
  const placed = new Map(nodes.map((node) => [node.contact.id, node]));
  const person = placed.get(selected)?.contact;

  const edges = nodes.flatMap((from) =>
    linksOf(from.contact.id).flatMap((link) => {
      const to = link.id && link.owner === from.contact.id ? placed.get(link.id) : undefined;
      return to ? [{ key: `${link.owner}-${link.index}`, from, to, type: link.type }] : [];
    })
  );
  const near = new Set([selected]);
  for (const { from, to } of edges) {
    if (from.contact.id === selected) near.add(to.contact.id);
    if (to.contact.id === selected) near.add(from.contact.id);
  }
  const touches = (edge: (typeof edges)[number]) =>
    edge.from.contact.id === selected || edge.to.contact.id === selected;

  /** The middle of a line, or a point next to it when the owner is in the way. */
  const labelSpot = ({ from, to }: (typeof edges)[number]) => {
    const at = (part: number) => ({
      x: from.x + (to.x - from.x) * part,
      y: from.y + (to.y - from.y) * part,
    });
    const middle = at(0.5);
    const covered = Math.hypot(middle.x - 50, middle.y - 50) < 8;
    const { x, y } = covered ? at(0.3) : middle;
    return { left: `${x}%`, top: `${y}%` };
  };

  return (
    <section className="panel map">
      <div className="graph">
        <svg aria-hidden="true">
          {nodes.map(({ contact, x, y }) => (
            <line key={contact.id} className="known" x1="50%" y1="50%" x2={`${x}%`} y2={`${y}%`} />
          ))}
          {edges.map((edge) => (
            <line
              key={edge.key}
              className={`edge ${person && !touches(edge) ? "faded" : ""}`}
              x1={`${edge.from.x}%`}
              y1={`${edge.from.y}%`}
              x2={`${edge.to.x}%`}
              y2={`${edge.to.y}%`}
            />
          ))}
        </svg>
        {captions.map(({ label, x, y }) => (
          <span key={label} className="caption" style={{ left: `${x}%`, top: `${y}%` }}>
            {label}
          </span>
        ))}
        <span className="center you">You</span>
        {nodes.map(({ contact, x, y }) => (
          <button
            type="button"
            key={contact.id}
            className={`node ${person && !near.has(contact.id) ? "faded" : ""}`}
            aria-pressed={contact.id === selected}
            style={{ left: `${x}%`, top: `${y}%` }}
            onClick={() => select(contact.id === selected ? "" : contact.id)}
          >
            <Avatar name={contact.data.name} contact={contact} size={44} />
            <span>{contact.data.name}</span>
          </button>
        ))}
        {edges.map((edge) => (
          <span
            key={edge.key}
            className={`edge-label ${person ? (touches(edge) ? "strong" : "faded") : ""}`}
            style={labelSpot(edge)}
          >
            {edge.type}
          </span>
        ))}
      </div>
      {person && (
        <aside className="panel map-person" aria-label={person.data.name}>
          <div className="row">
            <Avatar name={person.data.name} contact={person} size={44} />
            <div className="grow">
              <h3>{person.data.name}</h3>
              <small>{job(person.data)}</small>
            </div>
            <CloseButton close={() => select("")} />
          </div>
          <h4>Linked To</h4>
          {linksOf(person.id).map((link) => (
            <div className="row linked" key={`${link.owner}-${link.index}`}>
              <Avatar name={link.name} size={30} />
              <span>
                <strong>{link.name}</strong>
                <small>{link.label}</small>
              </span>
            </div>
          ))}
          {!linksOf(person.id).length && <small>No Relationships Yet</small>}
          <button type="button" className="button" onClick={() => open(person.id)}>
            Open {person.data.name}
          </button>
        </aside>
      )}
      <footer className="map-footer">
        <span className="key-solid">Their Relationship to Each Other</span>
        <span className="key-dotted">How You Know Them</span>
        <span className="grow" />
        {pages > 1 && (
          <>
            <button
              type="button"
              className="button"
              disabled={!shownPage}
              onClick={() => setPage(shownPage - 1)}
            >
              Previous
            </button>
            {shownPage + 1} of {pages}
            <button
              type="button"
              className="button"
              disabled={shownPage + 1 >= pages}
              onClick={() => setPage(shownPage + 1)}
            >
              Next
            </button>
          </>
        )}
      </footer>
    </section>
  );
}
