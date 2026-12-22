import type { Facet } from "@web/types";
import { Plus, X } from "lucide-react";
import { useId, useState } from "react";

export function LabelPicker({
  tags,
  known,
  change,
}: {
  tags: string[];
  known: Facet[];
  change: (tags: string[]) => void;
}) {
  const [typing, setTyping] = useState(false);
  const list = useId();
  function add(text: string) {
    const tag = text.trim();
    if (tag && !tags.some((item) => item.toLowerCase() === tag.toLowerCase()))
      change([...tags, tag]);
    setTyping(false);
  }
  return (
    <div className="label-picker">
      {tags.map((tag) => (
        <button
          type="button"
          key={tag}
          className="chip small"
          aria-label={`Remove ${tag}`}
          onClick={() => change(tags.filter((item) => item !== tag))}
        >
          {tag}
          <X />
        </button>
      ))}
      {typing ? (
        <>
          <input
            aria-label="New Label"
            list={list}
            // biome-ignore lint/a11y/noAutofocus: the owner just pressed the button to type here
            autoFocus
            onBlur={({ target }) => add(target.value)}
            onKeyDown={(event) => {
              if (event.key !== "Enter") return;
              event.preventDefault();
              add(event.currentTarget.value);
            }}
          />
          <datalist id={list}>
            {known.map(({ value }) => (
              <option key={value} value={value} />
            ))}
          </datalist>
        </>
      ) : (
        <button type="button" className="chip small" onClick={() => setTyping(true)}>
          <Plus />
          Label
        </button>
      )}
    </div>
  );
}
