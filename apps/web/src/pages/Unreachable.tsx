import { Failure } from "@web/components/Controls";

/** The first page could not find out whether the contacts are unlocked. */
export function Unreachable({ failure, retry }: { failure: string; retry: () => void }) {
  return (
    <main className="unlock">
      <title>Rolodex</title>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          retry();
        }}
      >
        <img src="/icon.svg" width="60" height="60" alt="" />
        <h1>Rolodex Is Not Answering</h1>
        <Failure text={failure} />
        <button type="submit" className="button accent">
          Try Again
        </button>
      </form>
    </main>
  );
}
