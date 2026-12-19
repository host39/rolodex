import React, { useEffect, useRef } from "react";
import { X, Phone, MessageSquare, Mail, Star } from "lucide-react";

export const path = (id) => "/api/contacts/" + encodeURIComponent(id);
export async function request(url, method = "GET", payload, signal) {
  const response = await fetch(url, {
    method,
    signal,
    cache: "no-store",
    redirect: "error",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const result = await response.json().catch(() => null);
  if (!response.ok || result === null) {
    if (response.status === 401 && url != "/api/session")
      window.dispatchEvent(new Event("locked"));
    throw Error(result?.error || "Cannot Reach the Local Rolodex Service");
  }
  return result;
}
export function Icon({ name, children, ...props }) {
  return (
    <button
      className="icon"
      aria-label={name}
      title={name}
      type="button"
      {...props}
    >
      {children}
    </button>
  );
}
export function Close({ close }) {
  return (
    <Icon name="Close" onClick={close}>
      <X />
    </Icon>
  );
}
export function Dialog({ title, children, close, kind = "" }) {
  const ref = useRef();
  useEffect(() => {
    const dialog = ref.current;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className={kind}
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      {kind !== "drawer" && (
        <header>
          <h2>{title}</h2>
          <Close close={close} />
        </header>
      )}
      {children}
    </dialog>
  );
}
export function Avatar({ record, size = 32 }) {
  const words = record.data.name.split(/\s+/).filter(Boolean);
  const initials = words
    .slice(0, 1)
    .concat(words.length > 1 ? [words.at(-1)] : [])
    .map((word) => [...word][0])
    .join("")
    .toUpperCase();
  const photo = record.hasPhoto || record.data.photos?.length;
  return (
    <span
      aria-hidden
      className={"avatar tone" + (record.data.name.charCodeAt(0) % 5)}
      style={{ width: size, height: size, fontSize: size * 0.36 }}
    >
      {photo ? (
        <img
          loading="lazy"
          alt=""
          src={path(record.id) + "/photo?v=" + record.revision}
        />
      ) : (
        initials
      )}
    </span>
  );
}
export function Tags({ data }) {
  return (
    <span className="tags">
      {data.tags?.map((tag, index) => (
        <span key={index}>{tag}</span>
      ))}
    </span>
  );
}
export function Favorite({ record, update }) {
  return (
    <Icon
      name={record.data.starred ? "Unstar" : "Star"}
      aria-pressed={!!record.data.starred}
      onClick={() => update(record, { starred: !record.data.starred })}
    >
      <Star className={record.data.starred ? "gold" : ""} />
    </Icon>
  );
}
export const job = (data) =>
  [data.work, data.employer].filter(Boolean).join(", ");
export function Actions({ data, compact }) {
  const number = data.numbers?.[0],
    email = data.custom?.Email;
  return (
    <div className="actions">
      {[
        ["Call", Phone, "tel:", number],
        ["Message", MessageSquare, "sms:", number],
        ["Email", Mail, "mailto:", email],
      ].map(
        ([label, Symbol, scheme, address]) =>
          address && (
            <a
              key={label}
              aria-label={label}
              href={
                scheme +
                encodeURIComponent(address)
                  .replace("%40", "@")
                  .replace("%2B", "+")
              }
            >
              <Symbol />
              {!compact && label}
            </a>
          ),
      )}
    </div>
  );
}
export function Tabs({ options, value, change }) {
  return (
    <div className="tabs">
      {options.map((option) => (
        <button
          type="button"
          key={option}
          aria-pressed={option === value}
          onClick={() => change(option)}
        >
          {option}
        </button>
      ))}
    </div>
  );
}
export function Toggle({ label, value, toggle, description }) {
  return (
    <button
      className="toggle"
      type="button"
      role="switch"
      aria-checked={!!value}
      onClick={() => toggle(!value)}
    >
      <span>
        {label}
        {description && <small>{description}</small>}
      </span>
      <i />
    </button>
  );
}
