import { Failure } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { DropFile } from "@web/components/DropFile";
import { readMedia } from "@web/media";
import type { Media } from "@web/types";
import { message } from "@web/vault";
import { useState } from "react";

const TYPES = ["image/jpeg", "image/png", "image/webp"];

/** The first photo is the best one: the app shows it, and Phone Sync sends it. */
export function ChoosePhoto({
  photos,
  change,
  close,
}: {
  photos: Media[];
  change: (photos: Media[]) => void;
  close: () => void;
}) {
  const [error, setError] = useState("");
  const [chosen, choose] = useState(photos);
  async function add(file: File) {
    setError("");
    try {
      if (!TYPES.includes(file.type)) throw Error("Choose a JPEG, PNG or WebP Photo");
      const photo = await readMedia(file);
      choose((current) => [photo, ...current]);
    } catch (reason) {
      setError(message(reason));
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
              // biome-ignore lint/suspicious/noArrayIndexKey: two photos can share a name
              key={`${photo.name}-${index}`}
              aria-pressed={!index}
              aria-label={`Use ${photo.name}`}
              onClick={() => choose([photo, ...chosen.filter((item) => item !== photo)])}
            >
              <img alt="" src={`data:${photo.mime};base64,${photo.data}`} />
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
