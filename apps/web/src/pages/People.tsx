import { account, people } from "@web/api";
import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { Input, useStep } from "@web/components/Form";
import type { Question } from "@web/dialogs/Confirm";
import { Setting } from "@web/pages/Settings";
import { server } from "@web/shell";
import type { Person } from "@web/types";
import { useRead } from "@web/vault";
import { Copy } from "lucide-react";
import { type FormEvent, useCallback, useState } from "react";

const toLink = (enrollment: string) => `${server.get()}/#enroll=${enrollment}`;

function HandOut({
  username,
  enrollment,
  close,
}: {
  username: string;
  enrollment: string;
  close: () => void;
}) {
  const [copied, setCopied] = useState(false);
  const link = toLink(enrollment);
  return (
    <Dialog title={`A Link for ${username}`} kind="small" close={close}>
      <p>
        Give It Only to Them. They Choose Their Password With It, Once, Within Three Days. It Is Not
        Shown Again.
      </p>
      <label className="field">
        Link
        <input readOnly value={link} onFocus={({ target }) => target.select()} />
      </label>
      <footer>
        <button
          type="button"
          className="button accent"
          onClick={() => navigator.clipboard.writeText(link).then(() => setCopied(true))}
        >
          <Copy />
          {copied ? "Copied" : "Copy Link"}
        </button>
      </footer>
    </Dialog>
  );
}

/** Who has an account on this server. Nobody can read the contacts of somebody else. */
export function People({ ask }: { ask: (question: Question) => void }) {
  const [version, setVersion] = useState(0);
  const [username, setUsername] = useState("");
  const [link, setLink] = useState<{ username: string; enrollment: string }>();
  const { busy, error, run } = useStep();
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new version asks for a new read
  const read = useCallback(
    async () => ({ everyone: await people.list(), me: await account.whoAmI() }),
    [version]
  );
  const { result, error: failure } = useRead(read);
  const changed = () => setVersion((value) => value + 1);
  const invite = (event: FormEvent) => {
    event.preventDefault();
    run(async () => {
      const name = username.trim();
      setLink({ username: name, enrollment: await people.invite(name) });
      setUsername("");
      changed();
    });
  };
  const reset = (person: Person) =>
    ask({
      title: `New Password for ${person.username}?`,
      text: "Their Old Password Stops Working. They Need Their Recovery Key or Another Way to Unlock Their Contacts Again.",
      action: "Make a Link",
      run: async () =>
        setLink({
          username: person.username,
          enrollment: await people.resetPassword(person.id),
        }),
    });
  const remove = (person: Person) =>
    ask({
      title: `Delete ${person.username}?`,
      text: "Their Contacts, Photos and Files Are Deleted From the Server. Nothing Brings Them Back.",
      action: "Delete",
      danger: true,
      run: async () => {
        await people.remove(person.id);
        changed();
      },
    });
  return (
    <>
      <p>Everyone Has Contacts of Their Own. You Cannot Read Theirs, and They Cannot Read Yours.</p>
      <form className="row" onSubmit={invite}>
        <div className="grow">
          <Input
            label="Username"
            type="text"
            required
            autoComplete="off"
            autoCapitalize="none"
            spellCheck="false"
            value={username}
            change={setUsername}
          />
        </div>
        <button type="submit" className="button accent" disabled={busy}>
          Invite
        </button>
      </form>
      <Failure text={error || failure} />
      {result?.everyone.map((person) => (
        <Setting
          key={person.id}
          name={person.username}
          description={
            person.pending
              ? "Waits for You"
              : person.role === "administrator"
                ? "Manages This Server"
                : undefined
          }
        >
          {person.username !== result.me.username && (
            <>
              {person.pending ? (
                <button
                  type="button"
                  className="button"
                  onClick={() =>
                    run(async () => {
                      await people.approve(person.id);
                      changed();
                    })
                  }
                >
                  Approve
                </button>
              ) : (
                <button type="button" className="button" onClick={() => reset(person)}>
                  New Password
                </button>
              )}
              <button
                type="button"
                className="button quiet danger"
                aria-label={`Delete ${person.username}`}
                onClick={() => remove(person)}
              >
                Delete
              </button>
            </>
          )}
        </Setting>
      ))}
      {link && <HandOut {...link} close={() => setLink(undefined)} />}
    </>
  );
}
