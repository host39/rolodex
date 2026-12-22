import { session } from "@web/api";
import { Failure } from "@web/components/Controls";
import { message } from "@web/vault";
import { useState } from "react";

export function Unlock({ unlocked }: { unlocked: () => void }) {
  const [code, setCode] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function unlock() {
    setBusy(true);
    setError("");
    try {
      await session.unlock(code.trim());
      unlocked();
    } catch (reason) {
      setError(message(reason));
      setBusy(false);
    }
  }
  return (
    <main className="unlock">
      <title>Rolodex | Unlock</title>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          unlock();
        }}
      >
        <img src="/icon.svg" width="60" height="60" alt="" />
        <h1>Unlock Rolodex</h1>
        <p>Your Contacts Are Encrypted. Enter the Code Shown Where You Started Rolodex.</p>
        <label className="field">
          Unlock Code
          <input
            type="password"
            required
            autoComplete="off"
            // biome-ignore lint/a11y/noAutofocus: the only field on this page
            autoFocus
            value={code}
            onChange={({ target }) => setCode(target.value)}
          />
        </label>
        <Failure text={error} />
        <button type="submit" className="button accent" disabled={busy}>
          Unlock
        </button>
      </form>
    </main>
  );
}
