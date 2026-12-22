import { CloseButton } from "@web/components/Controls";
import { plural } from "@web/format";
import { ChevronRight, Sparkles } from "lucide-react";

export function ReviewBanner({
  count,
  review,
  dismiss,
}: {
  count: number;
  review: () => void;
  dismiss: () => void;
}) {
  return (
    <div className="banner">
      <Sparkles />
      <button type="button" className="banner-text" onClick={review}>
        <strong>{count === 1 ? "1 Thing" : `${count} Things`} to Review</strong>
        <span className="desktop-only">
          {" · "}
          {plural(count, "Possible Duplicate")}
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
