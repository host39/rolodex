import { CloseButton } from "@web/components/Controls";
import { plural } from "@web/format";
import { ChevronRight, Sparkles } from "lucide-react";

export function ReviewBanner({
  duplicates,
  conflicts,
  review,
  dismiss,
}: {
  duplicates: number;
  conflicts: number;
  review: () => void;
  dismiss: () => void;
}) {
  const count = duplicates + conflicts;
  const parts = [
    conflicts > 0 && `${plural(conflicts, "Contact")} Changed on Two Devices`,
    duplicates > 0 && plural(duplicates, "Possible Duplicate"),
  ];
  return (
    <div className="banner">
      <Sparkles />
      <button type="button" className="banner-text" onClick={review}>
        <strong>{count === 1 ? "1 Thing" : `${count} Things`} to Review</strong>
        <span className="desktop-only">
          {" · "}
          {parts.filter(Boolean).join(" · ")}
        </span>
      </button>
      <button type="button" className="button desktop-only" onClick={review}>
        Review
      </button>
      <ChevronRight className="phone-only" />
      <span className="desktop-only">
        <CloseButton close={dismiss} />
      </span>
    </div>
  );
}
