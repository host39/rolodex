import { transfer } from "@web/api";
import type { Question } from "@web/dialogs/Confirm";
import { plural } from "@web/format";
import { saveFile } from "@web/media";
import type { Changes, Contact } from "@web/types";
import { Archive, Download, Merge, Smartphone, Tag, X } from "lucide-react";

export function SelectionBar({
  chosen,
  ask,
  each,
  label,
  merge,
  clear,
}: {
  chosen: Contact[];
  ask: (question: Question) => void;
  each: (change: (contact: Contact) => Changes) => Promise<void>;
  label: () => void;
  merge: () => void;
  clear: () => void;
}) {
  return (
    <div className="selection" role="toolbar" aria-label="Selected Contacts">
      <strong>{chosen.length} Selected</strong>
      <button type="button" onClick={label}>
        <Tag />
        <span>Add Label</span>
      </button>
      <button
        type="button"
        onClick={() =>
          ask({
            title: `Turn On Phone Sync for ${plural(chosen.length, "Contact")}?`,
            text: "Their Names, Numbers and Best Photos Go to Your Phone on the Next Sync.",
            action: "Turn On",
            run: () => each(() => ({ phone_sync: true })),
          })
        }
      >
        <Smartphone />
        <span>Phone Sync On</span>
      </button>
      <button
        type="button"
        disabled={chosen.length !== 2}
        title={chosen.length === 2 ? undefined : "Select Two Contacts to Merge"}
        onClick={merge}
      >
        <Merge />
        <span>Merge</span>
      </button>
      <button
        type="button"
        onClick={() =>
          ask({
            title: `Export ${plural(chosen.length, "Contact")}?`,
            text: "The File Holds Every Detail, Note and Photo Without Encryption. Store It Privately.",
            action: "Export",
            run: async () => {
              const result = await transfer.exportAll({ ids: chosen.map(({ id }) => id) });
              await saveFile("rolodex-contacts.json", JSON.stringify(result));
            },
          })
        }
      >
        <Download />
        <span>Export</span>
      </button>
      <button
        type="button"
        onClick={() =>
          ask({
            title: `Archive ${plural(chosen.length, "Contact")}?`,
            text: "They Leave Your Everyday List and Your Phone. You Can Restore Them From Archived.",
            action: "Archive",
            run: () => each(() => ({ archived: true })),
          })
        }
      >
        <Archive />
        <span>Archive</span>
      </button>
      <button type="button" aria-label="Clear Selection" onClick={clear}>
        <X />
      </button>
    </div>
  );
}
