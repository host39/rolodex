import type { useVault } from "@web/vault";
import { Plus, UsersRound } from "lucide-react";

/** What the page shows in place of contacts: a failure, the first load, or nothing to list. */
export function EmptyList({
  vault,
  filtered,
  clear,
  create,
  bring,
}: {
  vault: ReturnType<typeof useVault>;
  filtered: boolean;
  clear: () => void;
  create: () => void;
  bring: () => void;
}) {
  if (vault.error)
    return (
      <div className="empty panel">
        <p role="alert">{vault.error}</p>
        <button type="button" className="button" onClick={vault.refresh}>
          Try Again
        </button>
      </div>
    );
  if (vault.loading)
    return (
      <div className="empty panel" role="status">
        Loading Contacts…
      </div>
    );
  return (
    <div className="empty panel">
      <UsersRound />
      <h2>{filtered ? "No Matching Contacts" : "No Contacts Yet"}</h2>
      {filtered ? (
        <button type="button" className="button" onClick={clear}>
          Clear Filters
        </button>
      ) : (
        <div className="row">
          <button type="button" className="button accent" onClick={create}>
            <Plus />
            New Contact
          </button>
          <button type="button" className="button" onClick={bring}>
            Import Contacts
          </button>
        </div>
      )}
    </div>
  );
}
