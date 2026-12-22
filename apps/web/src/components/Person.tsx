import { photoUrl } from "@web/api";
import { entry } from "@web/format";
import type { Contact, ContactData } from "@web/types";
import { Mail, MessageSquare, Phone, Star } from "lucide-react";

const TONES = 6;

function initials(name: string) {
  const words = name.split(/\s+/).filter((word) => word && !/^(dr|mr|mrs|ms|prof)\.?$/i.test(word));
  const picked = words.length > 1 ? [words[0], words[words.length - 1]] : words;
  return picked
    .map((word) => [...word][0])
    .join("")
    .toUpperCase();
}

function tone(name: string) {
  let sum = 0;
  for (const letter of name) sum += letter.codePointAt(0) ?? 0;
  return sum % TONES;
}

export function Avatar({
  name,
  contact,
  size = 32,
}: {
  name: string;
  contact?: Contact;
  size?: number;
}) {
  const photo = contact && (contact.hasPhoto || contact.data.photos?.length);
  return (
    <span
      aria-hidden="true"
      className={`avatar tone-${tone(name)}`}
      style={{ width: size, height: size, fontSize: Math.round(size * 0.37) }}
    >
      {photo ? <img loading="lazy" alt="" src={photoUrl(contact)} /> : initials(name)}
    </span>
  );
}

export function Labels({ data }: { data: ContactData }) {
  if (!data.tags?.length) return null;
  return (
    <span className="labels">
      {[...new Set(data.tags)].map((tag) => (
        <span key={tag}>{tag}</span>
      ))}
    </span>
  );
}

export function StarButton({
  contact,
  toggle,
}: {
  contact: Contact;
  toggle: (contact: Contact) => void;
}) {
  const starred = Boolean(contact.data.starred);
  const name = starred ? "Unstar" : "Star";
  return (
    <button
      type="button"
      className="icon-button star"
      aria-label={name}
      title={name}
      aria-pressed={starred}
      onClick={() => toggle(contact)}
    >
      <Star />
    </button>
  );
}

export function ContactActions({
  data,
  compact = false,
}: {
  data: ContactData;
  compact?: boolean;
}) {
  const number = data.numbers?.[0]?.replace(/[^+\d]/g, "");
  const email = entry(data.custom, "Email");
  const actions = [
    { label: "Call", Icon: Phone, href: number && `tel:${number}` },
    { label: "Message", Icon: MessageSquare, href: number && `sms:${number}` },
    {
      label: "Email",
      Icon: Mail,
      href: email && `mailto:${encodeURIComponent(email).replace("%40", "@")}`,
    },
  ].filter(({ href }) => href);
  if (!actions.length) return null;
  return (
    <div className="contact-actions">
      {actions.map(({ label, Icon, href }) => (
        <a key={label} href={href} aria-label={`${label} ${data.name}`} title={label}>
          <Icon />
          {!compact && label}
        </a>
      ))}
    </div>
  );
}
