import { Dialog } from "@web/components/Dialog";

const GROUPS: [string, [string, string[]][]][] = [
  [
    "General",
    [
      ["Search", ["Ctrl", "K"]],
      ["Ask AI", ["Ctrl", "J"]],
      ["New Contact", ["C"]],
      ["Keyboard Shortcuts", ["Shift", "?"]],
    ],
  ],
  [
    "Views",
    [
      ["List", ["V", "L"]],
      ["Cards", ["V", "C"]],
      ["Relationships", ["V", "R"]],
      ["Review", ["G", "R"]],
    ],
  ],
  [
    "List",
    [
      ["Next or Previous", ["J", "K"]],
      ["Open", ["Enter"]],
      ["Select", ["X"]],
      ["Star", ["S"]],
    ],
  ],
  [
    "Contact",
    [
      ["Edit", ["E"]],
      ["Add Label", ["L"]],
      ["Add Relationship", ["R"]],
      ["Archive", ["Shift", "A"]],
    ],
  ],
];

export function Shortcuts({ close }: { close: () => void }) {
  return (
    <Dialog title="Keyboard Shortcuts" kind="wide" close={close}>
      <div className="grid shortcuts">
        {GROUPS.map(([title, items]) => (
          <section key={title}>
            <h4>{title}</h4>
            {items.map(([name, keys]) => (
              <div className="setting" key={name}>
                <span className="grow">{name}</span>
                {keys.map((key) => (
                  <kbd key={key}>{key}</kbd>
                ))}
              </div>
            ))}
          </section>
        ))}
      </div>
    </Dialog>
  );
}
