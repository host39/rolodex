import { Popover } from "@web/components/Controls";
import type { Preferences, SetPreference } from "@web/preferences";
import { ArrowDownUp, Check, ChevronDown } from "lucide-react";

export function SortMenu({ preferences, set }: { preferences: Preferences; set: SetPreference }) {
  const { sort, descending } = preferences;
  const byTime = sort === "Recently Added";
  const byName = (next: boolean) => {
    if (byTime) set("sort", "First Name");
    set("descending", next);
  };
  const orders: [string, boolean, () => void][] = [
    ["A to Z", !byTime && !descending, () => byName(false)],
    ["Z to A", !byTime && descending, () => byName(true)],
    ["Recently Added", byTime, () => set("sort", "Recently Added")],
  ];
  return (
    <span className="desktop-only">
      <Popover
        className="menu"
        button={(props) => (
          <button type="button" className="chip" title="Sort" {...props}>
            <ArrowDownUp />
            {orders.find(([, on]) => on)?.[0]}
            <ChevronDown />
          </button>
        )}
      >
        {(hide) =>
          orders.map(([name, on, choose]) => (
            <button
              type="button"
              key={name}
              className="menu-item"
              aria-pressed={on}
              onClick={() => {
                hide();
                choose();
              }}
            >
              <span className="grow">{name}</span>
              {on && <Check />}
            </button>
          ))
        }
      </Popover>
    </span>
  );
}
