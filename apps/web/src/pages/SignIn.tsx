import { account } from "@web/api";
import { Gate, Input, useStep } from "@web/components/Form";
import type { Welcome } from "@web/types";
import { useState } from "react";

function check(password: string, again: string) {
  if (password !== again) throw Error("The Two Passwords Are Different");
}

/** Signs in, or creates an account where the server allows it. */
export function SignIn({
  welcome,
  notice,
  signedIn,
}: {
  welcome: Welcome;
  notice?: string;
  signedIn: () => Promise<void>;
}) {
  const [creating, setCreating] = useState(welcome.needsSetup);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [setupToken, setSetupToken] = useState("");
  const { busy, error, run } = useStep();
  const submit = () =>
    run(async () => {
      if (creating) {
        check(password, again);
        await account.signUp(username.trim(), password, setupToken.trim() || undefined);
      } else await account.signIn(username.trim(), password);
      await signedIn();
    });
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
          !welcome.needsSetup && (
            <button type="button" className="button quiet" onClick={() => setCreating(false)}>
              I Have an Account
            </button>
          )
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
        welcome.registration !== "off" && (
          <button type="button" className="button quiet" onClick={() => setCreating(true)}>
            Create an Account
          </button>
        )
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
