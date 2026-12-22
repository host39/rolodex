import "@web/styles/loading.css";

/** The length of the name on each card, the last one in front. */
const CARDS = [30, 40, 24];

/** Cards turn over, one after the other. */
export function AppLoading({ label = "Opening Rolodex" }: { label?: string }) {
  return (
    <div role="status" className="app-loading">
      <svg aria-hidden="true" className="app-loading-art" viewBox="0 0 120 80">
        {CARDS.map((name, index) => (
          <g
            key={name}
            className={index ? "art-card" : undefined}
            style={{ animationDelay: `${(2 - index) * 0.45}s` }}
          >
            <rect className="art-panel" x={14} y={8} width={92} height={56} rx={6} />
            <circle className="art-accent" cx={34} cy={30} r={9} />
            <rect className="art-accent" x={52} y={23} width={name} height={5} rx={2.5} />
            <rect className="art-line" x={52} y={34} width={42} height={4} rx={2} />
            <rect className="art-line" x={24} y={50} width={62} height={4} rx={2} />
          </g>
        ))}
        <path className="art-rail" d="M8 68H112" />
      </svg>
      {label}
    </div>
  );
}
