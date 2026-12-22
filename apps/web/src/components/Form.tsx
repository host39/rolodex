import { Failure } from "@web/components/Controls";
import { message } from "@web/vault";
import { type ComponentProps, type ReactNode, useState } from "react";

/** Runs one step at a time, and keeps what went wrong. */
export function useStep() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function run(step: () => Promise<unknown>) {
    setBusy(true);
    setError("");
    try {
      await step();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
    }
  }
  return { busy, error, run };
}

export function Input({
  label,
  change,
  ...props
}: { label: string; change: (value: string) => void } & Omit<ComponentProps<"input">, "onChange">) {
  return (
    <label className="field">
      {label}
      <input {...props} onChange={({ target }) => change(target.value)} />
    </label>
  );
}

/** A page before the contacts are open, with one form on a card. */
export function Gate({
  title,
  text,
  action,
  waiting = "Working…",
  busy,
  error,
  disabled = false,
  submit,
  children,
  more,
}: {
  title: string;
  text?: ReactNode;
  action: string;
  waiting?: string;
  busy: boolean;
  error: string;
  disabled?: boolean;
  submit: () => void;
  children?: ReactNode;
  /** Other ways on from here, under the button. */
  more?: ReactNode;
}) {
  return (
    <main className="unlock">
      <title>{`Rolodex | ${title}`}</title>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <img src="/icon.svg" width="60" height="60" alt="" />
        <h1>{title}</h1>
        {text && <p>{text}</p>}
        <fieldset disabled={busy}>
          {children}
          <Failure text={error} />
          <button type="submit" className="button accent" disabled={busy || disabled}>
            {busy ? waiting : action}
          </button>
          {more}
        </fieldset>
      </form>
    </main>
  );
}
