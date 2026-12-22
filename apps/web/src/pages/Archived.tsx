import { contacts } from "@web/api";
import { Avatar } from "@web/components/Person";
import type { Question } from "@web/dialogs/Confirm";
import { job, monthOf } from "@web/format";
import type { Contact } from "@web/types";
import { message, useRead } from "@web/vault";
import { Archive, ArrowLeft, Search } from "lucide-react";
import { useCallback, useState } from "react";

export function Archived({
  back,
  ask,
  changed,
}: {
  back: () => void;
  ask: (question: Question) => void;
  /** Tells the rest of the app that active contacts changed. */
  changed: () => void;
}) {
  const [text, setText] = useState("");
  const [version, setVersion] = useState(0);
  const [failure, setFailure] = useState("");
  const query = text.trim();
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new version asks for a new read
  const read = useCallback(
    (signal: AbortSignal) => contacts.search(query ? { q: [query] } : {}, signal, true),
    [query, version]
  );
  const { result, error, loading } = useRead(read, query ? 250 : 0);

  async function restore(contact: Contact) {
    setFailure("");
    try {
      await contacts.update(contact, { archived: false });
      changed();
    } catch (reason) {
      setFailure(message(reason));
    } finally {
      setVersion((value) => value + 1);
    }
  }
  const remove = (contact: Contact) =>
    ask({
      title: `Delete ${contact.data.name} Forever?`,
      text: "Every Detail, Note and Photo Is Deleted From the Vault. This Cannot Be Undone.",
      action: "Delete Forever",
      danger: true,
      run: async () => {
        await contacts.remove(contact);
        setVersion((value) => value + 1);
        changed();
      },
    });

  return (
    <main className="page">
      <title>Rolodex | Archived</title>
      <button type="button" className="button quiet back" onClick={back}>
        <ArrowLeft />
        Contacts
      </button>
      <h1>Archived</h1>
      <p>Out of Your Everyday List and Off Your Phone, but Still Searchable Here.</p>
      <div className="search-box plain">
        <Search />
        <input
          type="search"
          aria-label="Search Archived"
          placeholder="Search"
          maxLength={512}
          value={text}
          onChange={({ target }) => setText(target.value)}
        />
      </div>
      {(error || failure) && <p role="alert">{error || failure}</p>}
      {result && result.length > 0 && (
        <table className="panel archive">
          <thead>
            <tr>
              <th>Name</th>
              <th>Was</th>
              <th>When</th>
              <th aria-label="Actions" />
            </tr>
          </thead>
          <tbody>
            {result.map((contact) => (
              <tr key={contact.id}>
                <td>
                  <span className="row">
                    <Avatar name={contact.data.name} contact={contact} />
                    <strong>{contact.data.name}</strong>
                  </span>
                </td>
                <td>{job(contact.data) || contact.data.met}</td>
                <td>
                  {contact.data.archived_on && `Archived ${monthOf(contact.data.archived_on)}`}
                </td>
                <td className="actions-cell">
                  <button
                    type="button"
                    className="button quiet"
                    aria-label={`Restore ${contact.data.name}`}
                    onClick={() => restore(contact)}
                  >
                    Restore
                  </button>
                  <button
                    type="button"
                    className="button quiet danger"
                    aria-label={`Delete ${contact.data.name} Forever`}
                    onClick={() => remove(contact)}
                  >
                    Delete Forever
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {loading && !result && <p role="status">Loading Contacts…</p>}
      {result?.length === 0 && !loading && (
        <div className="empty panel">
          <Archive />
          <h2>{query ? "No Matching Contacts" : "No Archived Contacts"}</h2>
        </div>
      )}
    </main>
  );
}
