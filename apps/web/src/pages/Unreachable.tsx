import { Gate } from "@web/components/Form";

/** The first page could not find out who can sign in. */
export function Unreachable({ failure, retry }: { failure: string; retry: () => void }) {
  return (
    <Gate
      title="Rolodex Is Not Answering"
      action="Try Again"
      busy={false}
      error={failure}
      submit={retry}
    />
  );
}
