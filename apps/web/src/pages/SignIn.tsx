import { account, codeOf } from "@web/api";
import { Gate, Input, useStep } from "@web/components/Form";
import { server } from "@web/shell";
import type { Welcome } from "@web/types";
import { useState } from "react";

function check(password: string, again: string) {
  if (password !== again) throw Error("The Two Passwords Are Different");
}

/** Asks an installed app's owner for the server. */
export function ChooseServer({ failure, chosen }: { failure?: string; chosen: () => void }) {
  const [address, setAddress] = useState(server.get() ?? "");
  const { busy, error, run } = useStep();
  return (
    <Gate
      title="Connect to Your Server"
      text="Rolodex Talks to No Other Computer"
      action="Continue"
      error={error || failure || ""}
      {...{ busy }}
      submit={() =>
        run(async () => {
          server.set(address);
          await chosen();
        })
      }
    >
      <Input
        label="Address"
        required
        placeholder="https://rolodex.example.com"
        inputMode="url"
        autoComplete="url"
        autoCapitalize="none"
        spellCheck="false"
        value={address}
        change={setAddress}
      />
    </Gate>
  );
}

/** Signs in, or creates an account where the server allows it. */
export function SignIn({
  welcome,
  notice,
  signedIn,
  chooseServer,
}: {
  welcome: Welcome;
  notice?: string;
  signedIn: () => Promise<void>;
  /** Only an installed app can go to another server. */
  chooseServer?: () => void;
}) {
  const [creating, setCreating] = useState(welcome.needsSetup);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [setupToken, setSetupToken] = useState("");
  const [distrusted, setDistrusted] = useState(false);
  const { busy, error, run } = useStep();
  const submit = () =>
    run(async () => {
      setDistrusted(false);
      if (creating) {
        check(password, again);
        await account.signUp(username.trim(), password, setupToken.trim() || undefined);
      } else await account.signIn(username.trim(), password);
      await signedIn().catch((reason) => {
        setDistrusted(codeOf(reason) === "UNTRUSTED");
        throw reason;
      });
    });
  const trustAgain = () =>
    run(async () => {
      await account.trustAgain(username);
      setDistrusted(false);
      await signedIn();
    });
  const anotherServer = chooseServer && (
    <button type="button" className="button quiet" onClick={chooseServer}>
      Use Another Server
    </button>
  );
  const usernameField = (
    <Input
      label="Username"
      required
      autoComplete="username"
      autoCapitalize="none"
      spellCheck="false"
      value={username}
      change={setUsername}
    />
  );
  if (creating)
    return (
      <Gate
        title={welcome.needsSetup ? "Set Up Rolodex" : "Create an Account"}
        text={
          welcome.needsSetup
            ? "The First Account Manages This Server. Its Log Shows the Setup Token."
            : "Your Password Never Leaves This Device"
        }
        action="Create Account"
        {...{ busy, error, submit }}
        more={
          <>
            {!welcome.needsSetup && (
              <button type="button" className="button quiet" onClick={() => setCreating(false)}>
                I Have an Account
              </button>
            )}
            {anotherServer}
          </>
        }
      >
        {welcome.needsSetup && (
          <Input
            label="Setup Token"
            type="password"
            required
            autoComplete="off"
            value={setupToken}
            change={setSetupToken}
          />
        )}
        {usernameField}
        <Input
          label="Password"
          type="password"
          required
          autoComplete="new-password"
          value={password}
          change={setPassword}
        />
        <Input
          label="Password Again"
          type="password"
          required
          autoComplete="new-password"
          value={again}
          change={setAgain}
        />
      </Gate>
    );
  return (
    <Gate
      title="Sign In to Rolodex"
      text={notice ?? "Your Contacts Are Encrypted. Only Your Devices Can Read Them."}
      action="Sign In"
      waiting="Signing In…"
      {...{ busy, error, submit }}
      more={
        <>
          {distrusted && (
            <button type="button" className="button quiet" onClick={trustAgain}>
              I Know Why the Key Is Gone or Older. Continue.
            </button>
          )}
          {welcome.registration !== "off" && (
            <button type="button" className="button quiet" onClick={() => setCreating(true)}>
              Create an Account
            </button>
          )}
          {anotherServer}
        </>
      }
    >
      {usernameField}
      <Input
        label="Password"
        type="password"
        required
        autoComplete="current-password"
        value={password}
        change={setPassword}
      />
    </Gate>
  );
}

/** Sets the password with the link that an administrator handed out. */
export function Enroll({ enrollment, done }: { enrollment: string; done: () => void }) {
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const { busy, error, run } = useStep();
  return (
    <Gate
      title="Choose Your Password"
      text="Your Password Never Leaves This Device, so Nobody Can Send It to You Later"
      action="Save Password"
      {...{ busy, error }}
      submit={() =>
        run(async () => {
          check(password, again);
          await account.enroll(enrollment, password);
          done();
        })
      }
    >
      <Input
        label="Password"
        type="password"
        required
        autoComplete="new-password"
        value={password}
        change={setPassword}
      />
      <Input
        label="Password Again"
        type="password"
        required
        autoComplete="new-password"
        value={again}
        change={setAgain}
      />
    </Gate>
  );
}
