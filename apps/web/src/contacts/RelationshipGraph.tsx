import { Avatar } from "@web/components/Person";
import type { Contact, Link } from "@web/types";

/** The small map on a contact: the person in the middle and everyone they are linked to. */
export function RelationshipGraph({
  contact,
  links,
  people,
  open,
}: {
  contact: Contact;
  links: Link[];
  people: Map<string, Contact>;
  open: (id: string) => void;
}) {
  const shown = links.slice(0, 8);
  const nodes = shown.map((link, index) => {
    const angle = (2 * Math.PI * (index + 0.5)) / shown.length - Math.PI / 2;
    return { link, x: 50 + 36 * Math.cos(angle), y: 48 + 34 * Math.sin(angle) };
  });
  return (
    <div className="graph small">
      <svg aria-hidden="true">
        {nodes.map(({ link, x, y }) => (
          <line
            key={`${link.owner}-${link.index}`}
            className="edge"
            x1="50%"
            y1="48%"
            x2={`${x}%`}
            y2={`${y}%`}
          />
        ))}
      </svg>
      {nodes.map(({ link, x, y }) => (
        <span
          key={`${link.owner}-${link.index}`}
          className="edge-label"
          style={{ left: `${(50 + x) / 2}%`, top: `${(48 + y) / 2}%` }}
        >
          {link.type}
        </span>
      ))}
      <span className="center" style={{ top: "48%" }}>
        <Avatar name={contact.data.name} contact={contact} size={56} />
      </span>
      {nodes.map(({ link, x, y }) => (
        <button
          type="button"
          key={`${link.owner}-${link.index}`}
          className="node"
          disabled={!link.id}
          style={{ left: `${x}%`, top: `${y}%` }}
          onClick={() => link.id && open(link.id)}
        >
          <Avatar name={link.name} contact={link.id ? people.get(link.id) : undefined} size={40} />
          <span>{link.name}</span>
        </button>
      ))}
    </div>
  );
}
