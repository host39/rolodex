import { onPhone } from "@web/phone";
import { Upload } from "lucide-react";
import { useState } from "react";

export function DropFile({
  label,
  accept,
  pick,
}: {
  label: string;
  accept: string;
  pick: (file: File) => void;
}) {
  const [over, setOver] = useState(false);
  return (
    <label
      className={`drop ${over ? "over" : ""}`}
      onDragOver={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        const file = event.dataTransfer.files[0];
        if (file) pick(file);
      }}
    >
      <Upload />
      {!onPhone && label}
      <span className="button">Choose File</span>
      <input
        type="file"
        aria-label="Choose File"
        accept={accept}
        onChange={({ target }) => {
          const file = target.files?.[0];
          target.value = "";
          if (file) pick(file);
        }}
      />
    </label>
  );
}
