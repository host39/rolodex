import { Toggle } from "@web/components/Controls";
import { saveFile } from "@web/shell";
import { Copy, Download } from "lucide-react";
import { useState } from "react";

/** A new recovery key to write down. It is shown once. */
export function RecoveryKey({
  value,
  saved,
  setSaved,
}: {
  value: string;
  saved: boolean;
  setSaved: (saved: boolean) => void;
}) {
  const [copied, setCopied] = useState(false);
  return (
    <>
      <code className="recovery-key" data-testid="recovery-key">
        {value}
      </code>
      <div className="row">
        <button
          type="button"
          className="button"
          onClick={() => navigator.clipboard.writeText(value).then(() => setCopied(true))}
        >
          <Copy />
          {copied ? "Copied" : "Copy"}
        </button>
        <button
          type="button"
          className="button"
          onClick={() => saveFile("rolodex-recovery-key.txt", `${value}\n`)}
        >
          <Download />
          Save as a File
        </button>
      </div>
      <Toggle
        className="boxed"
        label="I Saved My Recovery Key"
        description="Keep It Away From This Device"
        value={saved}
        toggle={setSaved}
      />
    </>
  );
}
