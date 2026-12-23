import { CloseButton } from "@web/components/Controls";
import { plural } from "@web/format";
import { ChevronRight, Sparkles } from "lucide-react";

export function ReviewBanner({
  duplicates,
  conflicts,
  fixes,
  review,
  dismiss,
}: {
  duplicates: number;
  conflicts: number;
  fixes: number;
  review: () => void;
  dismiss: () => void;
}) {
  const count = duplicates + conflicts + fixes;
  const parts = [
    conflicts > 0 && `${plural(conflicts, "Change")} on Two Devices at Once`,
    fixes > 0 && plural(fixes, "Probable Mistake"),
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
