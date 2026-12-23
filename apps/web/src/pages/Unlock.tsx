import { account, codeOf, keys } from "@web/api";
import { Toggle } from "@web/components/Controls";
import { Gate, Input, useStep } from "@web/components/Form";
import { RecoveryKey } from "@web/components/RecoveryKey";
import { hasSecurityKeys } from "@web/securityKeys";
import { onAndroid } from "@web/shell";
import type { WayKind } from "@web/types";
import { useEffect, useState } from "react";

const WAYS: Record<WayKind, { title: string; field: string; text: string; autoComplete: string }> =
  {
    password: {
      title: "Password",
      field: "Password",
      text: "Your Contacts Are Encrypted. Enter Your Password to Open Them.",
      autoComplete: "current-password",
    },
    passphrase: {
      title: "Passphrase",
      field: "Passphrase",
      text: "Your Contacts Are Encrypted. Enter Your Passphrase to Open Them.",
      autoComplete: "off",
    },
    security_key: {
      title: "Security Key",
      field: "",
      text: "Your Contacts Are Encrypted. Have Your Security Key Ready.",
      autoComplete: "off",
    },
    recovery_key: {
      title: "Recovery Key",
      field: "Recovery Key",
      text: "Enter the Recovery Key That You Saved When You Started",
      autoComplete: "off",
    },
  };
const ORDER: WayKind[] = ["password", "security_key", "passphrase", "recovery_key"];

/** Opens an installed app with what the secret store of the system kept. */
export function Reopen({
  opened,
  otherwise,
}: {
  opened: () => Promise<void>;
  /** The other ways to unlock, or signing in again. */
  otherwise: () => Promise<void>;
}) {
  const { busy, error, run } = useStep();
  const open = () =>
    run(async () => {
      const access = await keys.recall();
      if (access === "unlocked") await opened();
      else if (access !== "refused") await otherwise();
    });
  // The first question comes without a tap.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only once
  useEffect(() => {
    open();
  }, []);
  return (
    <Gate
      title="Unlock Rolodex"
      text={onAndroid ? "Use Your Fingerprint or Screen Lock" : "This Computer Keeps Your Key"}
      action="Unlock"
      waiting="Opening…"
      {...{ busy, error }}
      submit={open}
      more={
        <button type="button" className="button quiet" onClick={() => run(otherwise)}>
          Use Another Way
        </button>
      }
    />
  );
}

/** Opens the contacts with a way that the account has. */
export function Unlock({
  problem = "",
  unlocked,
  signOut,
}: {
  /** What went wrong when Rolodex locked. */
  problem?: string;
  unlocked: () => Promise<void>;
  signOut: () => Promise<void>;
}) {
  const [kinds, setKinds] = useState<WayKind[]>([]);
  const [chosen, choose] = useState<WayKind>();
  const [secret, setSecret] = useState("");
  const [username, setUsername] = useState("");
  const { busy, error, run } = useStep();
  useEffect(() => {
    account.whoAmI().then((me) => setUsername(me.username));
    keys.ways().then((ways) => {
      const usable = ways.filter(
        ({ kind, stale }) => !stale && (kind !== "security_key" || hasSecurityKeys())
      );
      setKinds(ORDER.filter((kind) => usable.some((way) => way.kind === kind)));
    });
  }, []);
  const kind = chosen ?? kinds[0];
  if (!kind) return <main className="unlock" />;
  const way = WAYS[kind];
  return (
    <Gate
      title="Unlock Rolodex"
      text={way.text}
      action={kind === "security_key" ? "Use Security Key" : "Unlock"}
      waiting="Opening…"
      busy={busy}
      error={error || problem}
      submit={() =>
        run(async () => {
          if (kind === "security_key") await keys.unlockWithSecurityKey();
          else await keys.unlock(kind, secret.trim());
          await unlocked();
        })
      }
      more={
        <>
          {kinds
            .filter((other) => other !== kind)
            .map((other) => (
              <button
                type="button"
                key={other}
                className="button quiet"
                onClick={() => {
                  setSecret("");
                  choose(other);
                }}
              >
                Use {WAYS[other].title}
              </button>
            ))}
          <button type="button" className="button quiet" onClick={() => run(signOut)}>
            Sign Out {username}
          </button>
        </>
      }
    >
      {kind === "password" && <input hidden readOnly autoComplete="username" value={username} />}
      {way.field && (
        <Input
          key={kind}
          label={way.field}
          type={kind === "recovery_key" ? "text" : "password"}
          required
          autoFocus
          spellCheck="false"
          autoComplete={way.autoComplete}
          value={secret}
          change={setSecret}
        />
      )}
    </Gate>
  );
}

/** Makes the key of a new account, after the person saved the way back. */
export function StartEncryption({ unlocked }: { unlocked: () => Promise<void> }) {
  const [recoveryKey, setRecoveryKey] = useState("");
  const [saved, setSaved] = useState(false);
  const [withPassword, setWithPassword] = useState(true);
  const [password, setPassword] = useState("");
  const [asking, setAsking] = useState(false);
  const { busy, error, run } = useStep();
  useEffect(() => {
    keys.createRecoveryKey().then(setRecoveryKey);
  }, []);
  return (
    <Gate
      title="Save Your Recovery Key"
      text="Your Contacts Are Encrypted Before They Leave This Device. If You Lose Every Other Way to Unlock Them, Only This Key Opens Them."
      action="Start"
      waiting="Encrypting…"
      disabled={!saved}
      {...{ busy, error }}
      submit={() =>
        run(async () => {
          try {
            await keys.create(recoveryKey, withPassword, password || undefined);
          } catch (reason) {
            if (codeOf(reason) === "PASSWORD_NEEDED") setAsking(true);
            throw reason;
          }
          await unlocked();
        })
      }
    >
      <RecoveryKey value={recoveryKey} {...{ saved, setSaved }} />
      <Toggle
        className="boxed"
        label="Unlock With My Password"
        description="Signing In Then Opens Your Contacts, Too"
        value={withPassword}
        toggle={setWithPassword}
      />
      {asking && (
        <Input
          label="Password"
          type="password"
          required
          autoComplete="current-password"
          value={password}
          change={setPassword}
        />
      )}
    </Gate>
  );
}
