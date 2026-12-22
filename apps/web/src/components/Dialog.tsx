import { CloseButton } from "@web/components/Controls";
import { useBack } from "@web/phone";
import { type ReactNode, useEffect, useRef } from "react";

/**
 * A modal over the page. The browser keeps focus inside and gives it back on close. A `drawer`
 * brings its own header.
 */
export function Dialog({
  title,
  subtitle,
  close,
  kind = "",
  children,
}: {
  title: string;
  subtitle?: string;
  close: () => void;
  kind?: "" | "drawer" | "wide" | "full" | "sheet" | "small";
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useBack(true, close);
  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    // The browser would focus the close button. Touch screens would open their keyboard.
    const field = element?.querySelector<HTMLElement>(
      "input:not([type]), input[type=text], select"
    );
    if (field && matchMedia("(hover: hover)").matches) field.focus();
    else element?.focus();
    return () => element?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      className={kind}
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        event.stopPropagation();
        close();
      }}
    >
      {kind !== "drawer" && (
        <header>
          <div className="grow">
            <h2>{title}</h2>
            {subtitle && <small>{subtitle}</small>}
          </div>
          <CloseButton close={close} />
        </header>
      )}
      {children}
    </dialog>
  );
}
