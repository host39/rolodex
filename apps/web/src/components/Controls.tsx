import { useBack } from "@web/phone";
import { X } from "lucide-react";
import { type ComponentProps, type ReactNode, useEffect, useRef, useState } from "react";

export function IconButton({
  name,
  children,
  ...props
}: { name: string } & ComponentProps<"button">) {
  return (
    <button type="button" className="icon-button" aria-label={name} title={name} {...props}>
      {children}
    </button>
  );
}

export function CloseButton({ close, disabled }: { close: () => void; disabled?: boolean }) {
  return (
    <IconButton name="Close" onClick={close} disabled={disabled}>
      <X />
    </IconButton>
  );
}

export function Tabs<Option extends string>({
  options,
  value,
  change,
  counts = {},
}: {
  options: readonly Option[];
  value: Option;
  change: (option: Option) => void;
  counts?: { [Key in Option]?: number };
}) {
  return (
    <div className="tabs">
      {options.map((option) => (
        <button
          type="button"
          key={option}
          aria-label={option}
          aria-pressed={option === value}
          onClick={() => change(option)}
        >
          {option}
          {counts[option] !== undefined && <span className="count">{counts[option]}</span>}
        </button>
      ))}
    </div>
  );
}

export function Segmented<Option extends string>({
  label,
  options,
  value,
  change,
}: {
  label: string;
  options: readonly Option[];
  value: Option;
  change: (option: Option) => void;
}) {
  return (
    <fieldset className="segmented" aria-label={label}>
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
    </fieldset>
  );
}

export function Toggle({
  label,
  description,
  value,
  toggle,
  className = "",
}: {
  label: string;
  description?: string;
  value: boolean;
  toggle: (value: boolean) => void;
  className?: string;
}) {
  return (
    <button
      type="button"
      className={`toggle ${className}`}
      role="switch"
      aria-label={label}
      aria-checked={value}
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

/** Opens a panel under its button. Escape, a click elsewhere, or `close` shuts it. */
export function Popover({
  button,
  className = "",
  children,
}: {
  button: (props: { "aria-expanded": boolean; onClick: () => void }) => ReactNode;
  className?: string;
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const area = useRef<HTMLDivElement>(null);
  useBack(open, () => setOpen(false));
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      if (!area.current?.contains(event.target as Node)) setOpen(false);
    };
    const pressed = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", pressed, true);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", pressed, true);
    };
  }, [open]);
  return (
    <div className="popover-area" ref={area}>
      {button({ "aria-expanded": open, onClick: () => setOpen(!open) })}
      {open && <div className={`popover ${className}`}>{children(() => setOpen(false))}</div>}
    </div>
  );
}

export function Failure({ text }: { text: string }) {
  return text ? (
    <p role="alert" className="failure">
      {text}
    </p>
  ) : null;
}
