import { files } from "@web/api";
import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { DropFile } from "@web/components/DropFile";
import { Photo } from "@web/components/Photo";
import type { StoredFile } from "@web/types";
import { message } from "@web/vault";
import { useState } from "react";

const TYPES = ["image/jpeg", "image/png", "image/webp"];

/** The first photo is the best one: the app shows it, and Phone Sync sends it. */
export function ChoosePhoto({
  photos,
  change,
  close,
}: {
  photos: StoredFile[];
  change: (photos: StoredFile[]) => void;
  close: () => void;
}) {
  const [error, setError] = useState("");
  const [adding, setAdding] = useState(0);
  const [chosen, choose] = useState(photos);
  async function add(file: File) {
    setError("");
    setAdding((count) => count + 1);
    try {
      const photo = await files.savePhoto(file);
      choose((current) => [photo, ...current]);
    } catch (reason) {
      setError(message(reason));
    } finally {
      setAdding((count) => count - 1);
    }
  }
  return (
    <Dialog
      title="Choose Photo"
      subtitle="The First Photo Is Used for Caller ID"
      close={close}
      kind="small"
    >
      {chosen.length > 0 && (
        <div className="photo-grid">
          {chosen.map((photo, index) => (
            <button
              type="button"
              key={photo.id}
              aria-pressed={!index}
              aria-label={`Use ${photo.name}`}
              onClick={() => choose([photo, ...chosen.filter((item) => item !== photo)])}
            >
              <Photo id={photo.preview ?? photo.id} />
            </button>
          ))}
        </div>
      )}
      <DropFile label="Drop a Photo Here" accept={TYPES.join(",")} pick={add} />
      <Failure text={error} />
      <footer>
        {chosen.length > 0 && (
          <button
            type="button"
            className="button quiet danger"
            onClick={() => choose(chosen.slice(1))}
          >
            Remove First Photo
          </button>
        )}
        <span className="grow" />
        <button type="button" className="button quiet" onClick={close}>
          Cancel
        </button>
        <button
          type="button"
          className="button accent"
          disabled={adding > 0}
          onClick={() => {
            change(chosen);
            close();
          }}
        >
          Use Photo
        </button>
      </footer>
    </Dialog>
  );
}
