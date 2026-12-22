import { photos } from "@web/api";
import { type ReactNode, useEffect, useRef, useState } from "react";

/** Opens an encrypted photo once it comes into view, and shows `children` until then. */
export function Photo({ id, children }: { id: string; children?: ReactNode }) {
  const place = useRef<HTMLSpanElement>(null);
  const [link, setLink] = useState<{ id: string; url: string }>();
  useEffect(() => {
    let gone = false;
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      observer.disconnect();
      photos
        .link(id)
        .then((url) => gone || setLink({ id, url }))
        .catch(() => {});
    });
    // The span itself has no box to see.
    const frame = place.current?.parentElement;
    if (frame) observer.observe(frame);
    return () => {
      gone = true;
      observer.disconnect();
    };
  }, [id]);
  return (
    <span className="photo" ref={place}>
      {link?.id === id ? <img alt="" src={link.url} /> : children}
    </span>
  );
}
