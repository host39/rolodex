import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { Avatar } from "@web/components/Person";
import { job, possessive } from "@web/format";
import type { Contact, StoredLink } from "@web/types";
import { message } from "@web/vault";
import { useState } from "react";

const TYPES = [
  "Spouse",
  "Partner",
  "Parent",
  "Child",
  "Sibling",
  "Friend",
  "Manager",
  "Report",
  "Introduced By",
];
const OTHER = "Other";

export function AddRelationship({
  person,
  self,
  people,
  add,
  close,
}: {
  /** Whose relationship this is, as shown in the title of the choices. */
  person: string;
  self?: string;
  people: Contact[];
  add: (link: StoredLink) => Promise<void>;
  close: () => void;
}) {
  const [text, setText] = useState("");
  const [target, setTarget] = useState<{ id?: string; name: string }>();
  const [type, setType] = useState("Friend");
  const [other, setOther] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const name = text.trim();
  const found = name
    ? people
        .filter(
          ({ id, data }) => id !== self && data.name.toLowerCase().includes(name.toLowerCase())
        )
        .slice(0, 5)
    : [];
  const pick = (choice: { id?: string; name: string }) => {
    setTarget(choice);
    setText(choice.name);
  };
  const kind = type === OTHER ? other.trim() : type;

  async function submit() {
    if (!target || !kind) return;
    setBusy(true);
    try {
      await add({ type: kind, ...(target.id ? { id: target.id } : { name: target.name }) });
      close();
    } catch (reason) {
      setError(message(reason));
      setBusy(false);
    }
  }

  return (
    <Dialog title="Add Relationship" close={close} kind="small">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          event.stopPropagation();
          submit();
        }}
      >
        <label className="field">
          Person
          <input
            value={text}
            required
            onChange={(event) => {
              setText(event.target.value);
              setTarget(undefined);
            }}
          />
        </label>
        {name && !target && (
          <div className="options">
            {found.map((contact) => (
              <button
                type="button"
                key={contact.id}
                className="menu-item tall"
                onClick={() => pick({ id: contact.id, name: contact.data.name })}
              >
                <Avatar name={contact.data.name} contact={contact} />
                <span>
                  {contact.data.name}
                  <small>{job(contact.data) || "Contact"}</small>
                </span>
              </button>
            ))}
            <button type="button" className="menu-item tall" onClick={() => pick({ name })}>
              <Avatar name={name} />
              <span>
                {name}
                <small>Add as a Name-Only Person</small>
              </span>
            </button>
          </div>
        )}
        <h4>
          {target?.name.split(" ")[0] ?? "They"} {target ? "Is" : "Are"} {possessive(person)}
        </h4>
        <div className="wrap">
          {[...TYPES, OTHER].map((option) => (
            <button
              type="button"
              key={option}
              className="chip"
              aria-pressed={option === type}
              onClick={() => setType(option)}
            >
              {option}
            </button>
          ))}
        </div>
        {type === OTHER && (
          <label className="field">
            Relationship
            <input required value={other} onChange={({ target }) => setOther(target.value)} />
          </label>
        )}
        <p>
          {target && !target.id
            ? "They Have No Contact of Their Own, Only a Name Here."
            : "Both People Show the Link, and It Appears on the Relationships Map."}
        </p>
        <Failure text={error} />
        <footer>
          <button type="button" className="button quiet" onClick={close}>
            Cancel
          </button>
          <button type="submit" className="button accent" disabled={busy || !target || !kind}>
            Add Relationship
          </button>
        </footer>
      </form>
    </Dialog>
  );
}
