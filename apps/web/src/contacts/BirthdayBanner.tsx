import { contacts } from "@web/api";
import { CloseButton } from "@web/components/Controls";
import { shortDate, today } from "@web/format";
import type { Contact } from "@web/types";
import { useRead } from "@web/vault";
import { Cake } from "lucide-react";
import { useCallback } from "react";

export function BirthdayBanner({
  days,
  records,
  open,
  dismiss,
}: {
  days: number;
  /** Read again when they change. */
  records: Contact[];
  open: (id: string) => void;
  dismiss: () => void;
}) {
  // biome-ignore lint/correctness/useExhaustiveDependencies: changed contacts ask for a new read
  const read = useCallback(() => contacts.birthdays(days), [days, records]);
  const { result: near = [] } = useRead(read);
  if (!near.length) return null;
  return (
    <section className="banner" aria-label="Birthdays">
      <Cake />
      <span className="banner-text wrap">
        <strong>{near.length === 1 ? "Birthday" : "Birthdays"}</strong>
        {near.map(({ id, name, date }) => (
          <button type="button" key={id} className="chip small" onClick={() => open(id)}>
            {name}
            <span className="value">{date === today() ? "Today" : shortDate(date)}</span>
          </button>
        ))}
      </span>
      <CloseButton close={dismiss} />
    </section>
  );
}
