import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { message } from "@web/vault";
import { useState } from "react";

export interface Question {
  title: string;
  text: string;
  action: string;
  danger?: boolean;
  run: () => Promise<void>;
}

export function Confirm({ question, close }: { question: Question; close: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function submit() {
    setBusy(true);
    setError("");
    try {
      await question.run();
      close();
    } catch (reason) {
      setError(message(reason));
      setBusy(false);
    }
  }
  return (
    <Dialog title={question.title} close={() => busy || close()} kind="small">
      <p>{question.text}</p>
      <Failure text={error} />
      <footer>
        <button type="button" className="button quiet" disabled={busy} onClick={close}>
          Cancel
        </button>
        <button
          type="button"
          className={`button ${question.danger ? "danger-fill" : "accent"}`}
          disabled={busy}
          onClick={submit}
        >
          {question.action}
        </button>
      </footer>
    </Dialog>
  );
}
