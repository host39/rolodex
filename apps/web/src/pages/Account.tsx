import { account, keys } from "@web/api";
import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { Input, useStep } from "@web/components/Form";
import { RecoveryKey } from "@web/components/RecoveryKey";
import type { Question } from "@web/dialogs/Confirm";
import { longDate, plural } from "@web/format";
import { Setting } from "@web/pages/Settings";
import { hasSecurityKeys } from "@web/securityKeys";
import type { SignedInDevice, Way, WayKind } from "@web/types";
import { useRead } from "@web/vault";
import { LockKeyhole } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";

const WAYS: Record<WayKind, string> = {
  password: "Password",
  passphrase: "Passphrase",
  security_key: "Security Key",
  recovery_key: "Recovery Key",
};

type Popup = "change" | "replace" | WayKind;

/** A dialog that saves something about the account and then closes. */
function AccountDialog({
  title,
  subtitle,
  action,
  disabled = false,
  save,
  close,
  children,
}: {
  title: string;
  subtitle?: string;
  action: string;
  disabled?: boolean;
  save: () => Promise<unknown>;
  close: () => void;
  children: ReactNode;
}) {
  const { busy, error, run } = useStep();
  return (
    <Dialog title={title} subtitle={subtitle} kind="small" close={() => busy || close()}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          run(async () => {
            await save();
            close();
          });
        }}
      >
        {children}
        <Failure text={error} />
        <footer>
          <button type="button" className="button quiet" disabled={busy} onClick={close}>
            Cancel
          </button>
          <button type="submit" className="button accent" disabled={busy || disabled}>
            {busy ? "Working…" : action}
          </button>
        </footer>
      </form>
    </Dialog>
  );
}

function ChangePassword({ close }: { close: () => void }) {
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [again, setAgain] = useState("");
  return (
    <AccountDialog
      title="Change Password"
      subtitle="Your Other Devices Have to Sign In Again"
      action="Change"
      close={close}
      save={async () => {
        if (next !== again) throw Error("The Two New Passwords Are Different");
        await account.changePassword(current, next);
      }}
    >
      <Input
        label="Current Password"
        type="password"
        required
        autoComplete="current-password"
        value={current}
        change={setCurrent}
      />
      <Input
        label="New Password"
        type="password"
        required
        autoComplete="new-password"
        value={next}
        change={setNext}
      />
      <Input
        label="New Password Again"
        type="password"
        required
        autoComplete="new-password"
        value={again}
        change={setAgain}
      />
    </AccountDialog>
  );
}

function AddWay({ kind, close }: { kind: WayKind; close: () => void }) {
  const [text, setText] = useState("");
  const [recoveryKey, setRecoveryKey] = useState("");
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    if (kind === "recovery_key") keys.createRecoveryKey().then(setRecoveryKey);
  }, [kind]);
  const forms: Record<
    WayKind,
    { subtitle: string; save: () => Promise<unknown>; field: ReactNode }
  > = {
    password: {
      subtitle: "Signing In Then Opens Your Contacts, Too",
      save: () => keys.addPassword(text),
      field: (
        <Input
          label="Password"
          type="password"
          required
          autoComplete="current-password"
          value={text}
          change={setText}
        />
      ),
    },
    passphrase: {
      subtitle: "At Least 12 Characters. Several Random Words Are Best.",
      save: () => keys.addPassphrase(text),
      field: (
        <Input
          label="Passphrase"
          type="password"
          required
          autoComplete="off"
          value={text}
          change={setText}
        />
      ),
    },
    security_key: {
      subtitle: "Your Browser May Ask for It Twice",
      save: () => keys.addSecurityKey(text.trim()),
      field: (
        <Input
          label="Name of the Security Key"
          type="text"
          required
          maxLength={64}
          value={text}
          change={setText}
        />
      ),
    },
    recovery_key: {
      subtitle: "It Is Shown Only Once",
      save: () => keys.addRecoveryKey(recoveryKey),
      field: <RecoveryKey value={recoveryKey} {...{ saved, setSaved }} />,
    },
  };
  const { subtitle, save, field } = forms[kind];
  return (
    <AccountDialog
      title={`Add a ${WAYS[kind]}`}
      action="Add"
      disabled={kind === "recovery_key" && !saved}
      {...{ subtitle, save, close }}
    >
      {field}
    </AccountDialog>
  );
}

function ReplaceKey({ close }: { close: () => void }) {
  const [password, setPassword] = useState("");
  const [recoveryKey, setRecoveryKey] = useState("");
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    keys.createRecoveryKey().then(setRecoveryKey);
  }, []);
  return (
    <AccountDialog
      title="Replace the Key"
      subtitle="Do This if Somebody Else May Have a Way to Unlock"
      action="Replace"
      disabled={!saved}
      close={close}
      save={() => keys.replace(password, recoveryKey)}
    >
      <p>
        Everything Is Encrypted Again. Old Recovery Keys, Passphrases and Security Keys Stop
        Working, and Your Password Keeps Working if It Unlocks Today.
      </p>
      <RecoveryKey value={recoveryKey} {...{ saved, setSaved }} />
      <Input
        label="Password"
        type="password"
        required
        autoComplete="current-password"
        value={password}
        change={setPassword}
      />
    </AccountDialog>
  );
}

/** The browser and the system in a `User-Agent`, as far as people know them. */
function describe({ userAgent }: SignedInDevice) {
  const find = (names: [string, string][]) => names.find(([mark]) => userAgent.includes(mark))?.[1];
  const browser = find([
    ["Firefox/", "Firefox"],
    ["Edg/", "Edge"],
    ["Chrome/", "Chrome"],
    ["Safari/", "Safari"],
  ]);
  const system = find([
    ["Android", "Android"],
    ["iPhone", "iPhone"],
    ["iPad", "iPad"],
    ["Windows", "Windows"],
    ["Mac OS", "Mac"],
    ["Linux", "Linux"],
  ]);
  return [browser, system].filter(Boolean).join(" on ") || "Unknown Device";
}

export function Account({
  ask,
  signOut,
  children,
}: {
  ask: (question: Question) => void;
  signOut: () => Promise<void>;
  /** When this device locks. */
  children: ReactNode;
}) {
  const [popup, setPopup] = useState<Popup>();
  const [version, setVersion] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new version asks for a new read
  const read = useCallback(
    async () => ({
      me: await account.whoAmI(),
      ways: await keys.ways(),
      unreadable: await keys.countUnreadable(),
      devices: await account.devices(),
    }),
    [version]
  );
  const { result, error } = useRead(read);
  const changed = () => setVersion((value) => value + 1);
  const close = () => {
    setPopup(undefined);
    changed();
  };
  const ways = result?.ways ?? [];
  const missing = (["password", "passphrase", "security_key", "recovery_key"] as const).filter(
    (kind) =>
      kind === "security_key"
        ? hasSecurityKeys()
        : kind === "recovery_key" || !ways.some((way) => way.kind === kind && !way.stale)
  );
  const remove = (way: Way) =>
    ask({
      title: `Remove This ${WAYS[way.kind]}?`,
      text: "It No Longer Unlocks Your Contacts. If Somebody Else Used It, Replace the Key, Too.",
      action: "Remove",
      danger: true,
      run: async () => {
        await keys.removeWay(way.id);
        changed();
      },
    });
  const endDevice = (device: SignedInDevice) =>
    ask({
      title: `Sign Out ${describe(device)}?`,
      text: "It Can No Longer Read or Change Anything on the Server",
      action: "Sign Out",
      run: async () => {
        await account.endDevice(device.id);
        changed();
      },
    });

  return (
    <>
      <p className="good">
        <LockKeyhole />
        Your Contacts Are End-to-End Encrypted. The Server Only Stores Locked Data.
      </p>
      <Failure text={error} />
      {Boolean(result?.unreadable) && (
        <p className="suggestion">
          {plural(result?.unreadable ?? 0, "Contact")} Cannot Be Opened Here. A Newer Version of
          Rolodex Wrote Them, or They Are Damaged.
        </p>
      )}
      <h4>Account</h4>
      <Setting name={result?.me.username ?? ""} description="You Are Signed In">
        <button type="button" className="button" onClick={() => setPopup("change")}>
          Change Password
        </button>
        <button
          type="button"
          className="button"
          onClick={() =>
            ask({
              title: "Sign Out of This Device?",
              text: "Its Encrypted Copy of Your Contacts Is Deleted. The Server Keeps Them.",
              action: "Sign Out",
              run: signOut,
            })
          }
        >
          Sign Out
        </button>
      </Setting>
      {children}
      <h4>Ways to Unlock</h4>
      {ways.map((way) => (
        <Setting
          key={way.id}
          name={way.kind === "security_key" ? way.label : WAYS[way.kind]}
          description={
            way.stale
              ? "Your Password Changed Since, so This No Longer Unlocks"
              : way.kind === "security_key"
                ? "Security Key"
                : undefined
          }
        >
          <button
            type="button"
            className="button quiet danger"
            aria-label={`Remove ${way.kind === "security_key" ? way.label : WAYS[way.kind]}`}
            onClick={() => remove(way)}
          >
            Remove
          </button>
        </Setting>
      ))}
      <div className="wrap">
        {missing.map((kind) => (
          <button type="button" key={kind} className="chip" onClick={() => setPopup(kind)}>
            Add {WAYS[kind]}
          </button>
        ))}
      </div>
      <Setting
        name="Encryption Key"
        description="Replace It if a Device or a Recovery Key Got Lost"
      >
        <button type="button" className="button" onClick={() => setPopup("replace")}>
          Replace
        </button>
      </Setting>
      <h4>Devices</h4>
      {result?.devices.map((device) => (
        <Setting
          key={device.id}
          name={describe(device)}
          description={
            device.current ? "This Device" : `Last Used ${longDate(device.lastUsedAt.slice(0, 10))}`
          }
        >
          {!device.current && (
            <button type="button" className="button quiet" onClick={() => endDevice(device)}>
              Sign Out
            </button>
          )}
        </Setting>
      ))}
      {popup === "change" && <ChangePassword close={close} />}
      {popup === "replace" && <ReplaceKey close={close} />}
      {popup && popup !== "change" && popup !== "replace" && <AddWay kind={popup} close={close} />}
    </>
  );
}
