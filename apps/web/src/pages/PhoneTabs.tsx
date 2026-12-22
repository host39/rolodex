import type { View } from "@web/preferences";
import { type LucideIcon, Sparkles, UsersRound, Waypoints } from "lucide-react";

export function PhoneTabs({
  current,
  reviews,
  show,
  review,
}: {
  current: string | false;
  reviews: number;
  show: (view: View) => void;
  review: () => void;
}) {
  const tabs: [string, LucideIcon, () => void][] = [
    ["Contacts", UsersRound, () => show("List")],
    ["Relationships", Waypoints, () => show("Relationships")],
    ["Review", Sparkles, review],
  ];
  return (
    <nav className="bottom" aria-label="Pages">
      {tabs.map(([name, Icon, action]) => (
        <button
          type="button"
          key={name}
          aria-label={name}
          aria-current={current === name ? "page" : undefined}
          onClick={action}
        >
          <span>
            <Icon />
            {name === "Review" && reviews > 0 && <i>{reviews}</i>}
          </span>
          {name}
        </button>
      ))}
    </nav>
  );
}
