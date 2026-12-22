import { session } from "@web/api";
import { Failure } from "@web/components/Controls";
import { ask, paintBars } from "@web/phone";
import { message } from "@web/vault";
import { FileKey, LockKeyhole } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";

const KEY_BYTES = 32;

async function readKey(file: File) {
  if (file.size !== KEY_BYTES) throw Error("This Is Not a Rolodex Key File");
  return btoa(String.fromCharCode(...new Uint8Array(await file.arrayBuffer())));
}

interface Opening {
  busy: boolean;
  error: string;
  /** Opens the session with the code that a step answers. */
  open: (step: () => Promise<{ code: string }>) => void;
}

function Connect({ busy, error, open }: Opening) {
  const [url, setUrl] = useState("https://");
  const [token, setToken] = useState("");
  const [file, setFile] = useState<File>();
  return (
    <Page title="Connect This Phone" text="Your Contacts Stay Encrypted on Your Server">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          open(async () => {
            if (!file) throw Error("Choose Your Key File");
            const vault = { url: url.trim(), token: token.trim(), key: await readKey(file) };
            return ask("connect", { vault });
          });
        }}
      >
        <label className="field">
          Server Address
          <input
            type="url"
            required
            autoComplete="off"
            value={url}
            onChange={({ target }) => setUrl(target.value)}
          />
        </label>
        <label className="field">
          Token
          <input
            type="password"
            required
            autoComplete="off"
            value={token}
            onChange={({ target }) => setToken(target.value)}
          />
        </label>
        <label className="key-file">
          <FileKey />
          <span className="grow">
            {file?.name ?? "Choose Your Key File"}
            <small>Copy It From the Computer Where You Use Rolodex</small>
          </span>
          <input
            type="file"
            aria-label="Key File"
            onChange={({ target }) => setFile(target.files?.[0])}
          />
        </label>
        <Failure text={error} />
        <button type="submit" className="button" disabled={busy}>
          {busy ? "Connecting…" : "Connect"}
        </button>
      </form>
    </Page>
  );
}

function Page({ title, text, children }: { title: string; text: string; children: ReactNode }) {
  return (
    <main className="phone-unlock">
      <title>{`Rolodex | ${title}`}</title>
      <img src="/icon-light.svg" width="76" height="76" alt="" />
      <h1>{title}</h1>
      <p>{text}</p>
      {children}
    </main>
  );
}

/** Opens Rolodex with the key this phone holds, or connects the phone first. */
export function PhoneUnlock({ unlocked }: { unlocked: () => void }) {
  const [status, setStatus] = useState<{ connected: boolean; fingerprint: boolean }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const read = useCallback(async () => setStatus(await ask("status", {})), []);
  useEffect(() => {
    read();
    ask("bars", { color: "#23303a", dark: true });
    return paintBars;
  }, [read]);

  async function open(step: () => Promise<{ code: string }>) {
    setBusy(true);
    setError("");
    try {
      await session.unlock((await step()).code);
      unlocked();
    } catch (reason) {
      setError(message(reason));
      // A changed screen lock ends the connection.
      await read();
      setBusy(false);
    }
  }

  if (!status) return <main className="phone-unlock" />;
  if (!status.connected) return <Connect {...{ busy, error, open }} />;
  const unlock = (screenLock: boolean) => open(() => ask("unlock", { screenLock }));
  return (
    <Page title="Unlock Rolodex" text="Your Contacts Are Encrypted on This Phone">
      <button type="button" className="button" disabled={busy} onClick={() => unlock(false)}>
        <LockKeyhole />
        {status.fingerprint ? "Unlock With Fingerprint" : "Unlock With Screen Lock"}
      </button>
      {status.fingerprint && (
        <button type="button" className="button other" disabled={busy} onClick={() => unlock(true)}>
          Use Screen Lock
        </button>
      )}
      <Failure text={error} />
    </Page>
  );
}
