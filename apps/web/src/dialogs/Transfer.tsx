import { transfer } from "@web/api";
import { Failure, Tabs, Toggle } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { DropFile } from "@web/components/DropFile";
import { plural } from "@web/format";
import { readText, saveFile } from "@web/media";
import type { ImportPreview } from "@web/types";
import { message } from "@web/vault";
import { ContactRound, FileJson, List } from "lucide-react";
import { useState } from "react";

const SOURCES = [
  {
    name: "vCard File",
    description: "From a Phone, Google Contacts or Outlook",
    accept: ".vcf,.vcard",
    Icon: ContactRound,
  },
  {
    name: "CSV File",
    description: "Columns Are Matched by Their Headings",
    accept: ".csv",
    Icon: List,
  },
  {
    name: "Rolodex File",
    description: "A JSON File Exported From Rolodex",
    accept: ".json",
    Icon: FileJson,
  },
];
const TABS = ["Import", "Export"] as const;

export function Transfer({ close, refresh }: { close: () => void; refresh: () => void }) {
  const [tab, setTab] = useState<(typeof TABS)[number]>("Import");
  const [source, setSource] = useState(SOURCES[0]);
  const [preview, setPreview] = useState<ImportPreview & { text: string }>();
  const [archivedOnly, setArchivedOnly] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
    }
  }
  const choose = (file: File) =>
    run(async () => {
      setPreview(undefined);
      const text = await readText(file, 16 * 1024 * 1024);
      setPreview({ ...(await transfer.preview(text)), text });
    });
  const apply = () =>
    run(async () => {
      if (!preview) return;
      setPreview(undefined);
      try {
        await transfer.apply(preview.text, preview.digest);
        close();
      } finally {
        refresh();
      }
    });
  const save = () =>
    run(async () => {
      const result = await transfer.exportAll(archivedOnly ? { archived: true } : {});
      await saveFile("rolodex-contacts.json", JSON.stringify(result));
      setConfirming(false);
    });

  return (
    <Dialog title="Import and Export" close={() => busy || close()}>
      <Tabs
        options={TABS}
        value={tab}
        change={(next) => {
          setTab(next);
          setPreview(undefined);
          setError("");
        }}
      />
      <fieldset disabled={busy}>
        {tab === "Import" ? (
          <>
            {SOURCES.map((option) => (
              <label key={option.name} className="source">
                <input
                  type="radio"
                  name="source"
                  checked={option === source}
                  onChange={() => {
                    setSource(option);
                    setPreview(undefined);
                  }}
                />
                <option.Icon />
                <span>
                  {option.name}
                  <small>{option.description}</small>
                </span>
              </label>
            ))}
            <DropFile label="Drop a File Here" accept={source.accept} pick={choose} />
            {preview && (
              <div className="preview">
                <h3>
                  {plural(preview.count, "Contact")} in This {preview.format} File
                </h3>
                <p>
                  {preview.names.slice(0, 8).join(", ")}
                  {preview.names.length > 8 && ` and ${preview.names.length - 8} More`}
                </p>
                {preview.warnings.map((warning) => (
                  <p className="suggestion" key={warning}>
                    {warning}
                  </p>
                ))}
              </div>
            )}
            <footer>
              <button type="button" className="button quiet" onClick={close}>
                Cancel
              </button>
              <button type="button" className="button accent" disabled={!preview} onClick={apply}>
                Import
              </button>
            </footer>
          </>
        ) : (
          <>
            <p>
              The File Holds Every Detail, Note and Photo Without Encryption. Store It Privately.
            </p>
            <Toggle
              className="boxed"
              label="Archived Contacts Only"
              description="Off Exports Active and Archived Contacts"
              value={archivedOnly}
              toggle={setArchivedOnly}
            />
            <Toggle
              className="boxed"
              label="I Will Keep This File Private"
              value={confirming}
              toggle={setConfirming}
            />
            <footer>
              <button type="button" className="button quiet" onClick={close}>
                Cancel
              </button>
              <button type="button" className="button accent" disabled={!confirming} onClick={save}>
                Export
              </button>
            </footer>
          </>
        )}
      </fieldset>
      {busy && <p role="status">Working…</p>}
      <Failure text={error} />
    </Dialog>
  );
}
