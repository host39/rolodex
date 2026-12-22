import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { LabelPicker } from "@web/contacts/LabelPicker";
import type { Facet } from "@web/types";
import { message } from "@web/vault";
import { useState } from "react";

export function AddLabel({
  title,
  known,
  save,
  close,
}: {
  title: string;
  known: Facet[];
  save: (tags: string[]) => Promise<void>;
  close: () => void;
}) {
  const [tags, setTags] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const offered = known.filter(({ value }) => !tags.includes(value)).slice(0, 12);
  async function submit() {
    setBusy(true);
    setError("");
    try {
      await save(tags);
      close();
    } catch (reason) {
      setError(message(reason));
      setBusy(false);
    }
  }
  return (
    <Dialog title={title} close={close} kind="small">
      <LabelPicker tags={tags} known={known} change={setTags} />
      {offered.length > 0 && (
        <>
          <h4>Labels in Use</h4>
          <div className="wrap">
            {offered.map(({ value }) => (
              <button
                type="button"
                key={value}
                className="chip"
                onClick={() => setTags([...tags, value])}
              >
                {value}
              </button>
            ))}
          </div>
        </>
      )}
      <Failure text={error} />
      <footer>
        <button type="button" className="button quiet" onClick={close}>
          Cancel
        </button>
        <button
          type="button"
          className="button accent"
          disabled={busy || !tags.length}
          onClick={submit}
        >
          Add Label
        </button>
      </footer>
    </Dialog>
  );
}
