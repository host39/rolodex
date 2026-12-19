import React, { useState } from "react";
import { ArrowRight, Download, FileUp } from "lucide-react";
import { Dialog, Toggle, Tabs, Avatar, request, path } from "./shared";

export function Transfer({ close, refresh }) {
  const [tab, setTab] = useState("Import"),
    [preview, setPreview] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [archived, setArchived] = useState(false);
  async function run(action) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(reason.message);
    } finally {
      setBusy(false);
    }
  }
  async function previewFile(file) {
    setPreview(null);
    if (!file) return;
    if (file.size > 16 * 1024 * 1024) throw Error("Choose a Smaller File");
    const text = await file.text();
    setPreview({
      ...(await request("/api/import/preview", "POST", { text })),
      text,
    });
  }
  async function apply() {
    const { text, digest } = preview;
    setPreview(null);
    try {
      await request("/api/import/apply", "POST", {
        text,
        digest,
        confirmed: true,
      });
      close();
    } finally {
      refresh();
    }
  }
  async function download() {
    if (
      !confirm(
        archived
          ? "Save an Unencrypted Copy of Archived Contacts?"
          : "Save an Unencrypted Copy of All Active and Archived Contacts?",
      )
    )
      return;
    const result = await request("/api/export", "POST", {
      ...(archived ? { archived: true } : {}),
      confirmed: true,
    });
    const href = URL.createObjectURL(
      new Blob([JSON.stringify(result)], { type: "application/json" }),
    );
    const anchor = document.createElement("a");
    anchor.href = href;
    anchor.download = "rolodex-contacts.json";
    anchor.click();
    setTimeout(() => URL.revokeObjectURL(href), 5000);
  }
  return (
    <Dialog title="Import and Export" close={() => !busy && close()}>
      <fieldset disabled={busy}>
        <Tabs
          options={["Import", "Export"]}
          value={tab}
          change={(choice) => {
            setTab(choice);
            setPreview(null);
            setError("");
          }}
        />
        {tab === "Import" ? (
          <>
            <label className="upload">
              <FileUp />
              Choose a vCard, CSV or JSON File
              <input
                type="file"
                accept=".csv,.json,.vcf,.vcard"
                onChange={(event) =>
                  run(() => previewFile(event.target.files[0]))
                }
              />
            </label>
            {preview && (
              <>
                <h3>
                  {preview.format} · {preview.count}{" "}
                  {preview.count === 1 ? "Contact" : "Contacts"}
                </h3>
                {preview.warnings?.map((warning, index) => (
                  <p className="banner" key={index}>
                    {warning}
                  </p>
                ))}
                <p>{preview.names.join(", ")}</p>
              </>
            )}
            <footer>
              <button onClick={close}>Cancel</button>
              <button
                disabled={!preview}
                className="primary"
                onClick={() => run(apply)}
              >
                Import
              </button>
            </footer>
          </>
        ) : (
          <>
            <p>
              Export All {archived ? "Archived" : "Active and Archived"}{" "}
              Contacts to an Unencrypted JSON File.
            </p>
            <Toggle
              label="Archived Contacts Only"
              value={archived}
              toggle={setArchived}
            />
            <footer>
              <button className="primary" onClick={() => run(download)}>
                <Download />
                Export
              </button>
            </footer>
          </>
        )}
      </fieldset>
      {busy && <p role="status">Working…</p>}
      {error && <p role="alert">{error}</p>}
    </Dialog>
  );
}
export function Review({ pairs, people, open, refresh, close }) {
  const [tab, setTab] = useState("Duplicates"),
    [plan, setPlan] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  async function run(action) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(reason.message);
    } finally {
      setBusy(false);
    }
  }
  async function compare(primary, secondary) {
    setPlan(null);
    const preview = await request("/api/duplicates/plan", "POST", {
      primary,
      secondary,
    });
    setPlan({ ...preview, primary, secondary });
  }
  async function apply() {
    const { primary, secondary, primaryRevision, secondaryRevision, changes } =
      plan;
    if ((await request(path(secondary))).revision !== secondaryRevision)
      throw Error("Contact Changed. Review Again.");
    await request(path(primary), "PATCH", {
      revision: primaryRevision,
      changes,
    });
    refresh();
    close();
  }
  return (
    <Dialog title="Review" close={() => !busy && close()}>
      <p>Nothing Changes Until You Choose</p>
      <fieldset disabled={busy}>
        <Tabs
          options={["Suggestions", "Duplicates"]}
          value={tab}
          change={setTab}
        />
        {tab === "Suggestions" ? (
          <Suggestions {...{ run, refresh, close }} />
        ) : (
          <>
            {!pairs.length && <p>No Possible Duplicates</p>}
            {pairs.map(({ left, right, reasons }) => (
              <section key={left + right} className="pair">
                <h4>{reasons.join(" · ")}</h4>
                <div className="grid">
                  {[left, right].map((id) => {
                    const person = people.get(id);
                    return person ? (
                      <button
                        key={id}
                        onClick={() => {
                          close();
                          open(id);
                        }}
                      >
                        <Avatar record={person} />
                        <span>
                          {person.data.name}
                          <small>
                            {person.data.numbers?.[0] ||
                              person.data.custom?.Email}
                          </small>
                        </span>
                      </button>
                    ) : (
                      <small key={id}>Contact Unavailable</small>
                    );
                  })}
                </div>
                {people.has(left) && people.has(right) && (
                  <button onClick={() => run(() => compare(left, right))}>
                    Compare
                    <ArrowRight />
                  </button>
                )}
                {plan &&
                  [left, right].includes(plan.primary) &&
                  [left, right].includes(plan.secondary) && (
                    <>
                      <p>
                        Copy Into {people.get(plan.primary).data.name}. Both
                        Contacts Will Remain Active.
                      </p>
                      <button
                        onClick={() =>
                          run(() => compare(plan.secondary, plan.primary))
                        }
                      >
                        Switch Direction
                      </button>
                      {plan.conflicts.length > 0 && (
                        <p>
                          Keep Existing Values for {plan.conflicts.join(", ")}
                        </p>
                      )}
                      {Object.entries(plan.changes).map(([key, val]) => (
                        <p key={key}>
                          <b>{key}</b>{" "}
                          {["photos", "attachments"].includes(key)
                            ? val.map((file) => file.name).join(", ")
                            : JSON.stringify(val)}
                        </p>
                      ))}
                      {Object.keys(plan.changes).length ? (
                        <button className="primary" onClick={() => run(apply)}>
                          Apply Changes
                        </button>
                      ) : (
                        <p>No New Fields</p>
                      )}
                    </>
                  )}
              </section>
            ))}
          </>
        )}
      </fieldset>
      {error && <p role="alert">{error}</p>}
    </Dialog>
  );
}

export function Settings({ prefs, set, close, people }) {
  const [tab, setTab] = useState("General");
  const fields = [
    ...new Set(people.flatMap((item) => Object.keys(item.data.custom || {}))),
  ];
  return (
    <Dialog title="Settings" close={close} kind="settings">
      <Tabs
        options={[
          "General",
          "Fields and Labels",
          "Phone Sync",
          "Privacy and Assistant",
        ]}
        value={tab}
        change={setTab}
      />
      {tab === "General" && (
        <>
          {Object.entries({
            theme: ["Theme", "Light", "Dark", "System"],
            view: ["Open In", "List", "Cards", "Relationships"],
            sort: ["Sort By", "A to Z", "Z to A"],
          }).map(([key, [name, ...values]]) => (
            <div className="setting row" key={key}>
              <strong className="grow">{name}</strong>
              <Tabs
                value={prefs[key]}
                change={(val) => set(key, val)}
                options={values}
              />
            </div>
          ))}
          <Toggle
            label="Starred at the Top"
            value={prefs.pin}
            toggle={(val) => set("pin", val)}
          />
          <Toggle
            label="Show the Review Banner"
            value={prefs.banner}
            toggle={(val) => set("banner", val)}
          />
        </>
      )}
      {tab === "Fields and Labels" && (
        <>
          <h4>Custom Fields</h4>
          <p>{fields.join(" · ") || "No Custom Fields Yet"}</p>
          <h4>Labels</h4>
          <p>
            {[...new Set(people.flatMap((item) => item.data.tags || []))].join(
              " · ",
            ) || "No Labels Yet"}
          </p>
          <p>Edit a Contact to Change Its Fields and Labels.</p>
        </>
      )}
      {tab === "Phone Sync" && (
        <>
          <h3>Selected for Phone Sync</h3>
          <p>
            {people
              .filter((item) => item.data.phone_sync)
              .map((item) => item.data.name)
              .join(", ") || "No Contacts Selected"}
          </p>
          <p>
            Choose Contacts From Their Overview. Run Rolodex Phone on Your
            Trusted Machine to Sync Names, Numbers and Photos.
          </p>
        </>
      )}
      {tab === "Privacy and Assistant" && (
        <>
          <h3>Local Vault</h3>
          <p>
            Contacts Are Decrypted on This Machine. Lock Rolodex When You Leave.
          </p>
          <p>
            No Assistant or Gallery Is Connected to This Browser. Manage Access
            in Your MCP Client.
          </p>
        </>
      )}
    </Dialog>
  );
}
export const labels = {
  tag: "Label",
  met: "Where Met",
  employer: "Company",
  relationship: "Relationship",
  city: "City",
  birthdayMonth: "Birthday In",
  phone_sync: "Phone Sync",
  hasPhoto: "Photo",
  hasCustom: "Custom Field",
  starred: "Starred",
  upcoming: "Coming Up",
  q: "Search",
};
export function Filters({ people, filters, change, close, field }) {
  const [draft, setDraft] = useState({ ...filters });
  const values = people.map((item) => item.data);
  const choices = {
    tag: values.flatMap((data) => data.tags || []),
    met: values.map((data) => data.met),
    employer: values.map((data) => data.employer),
    relationship: values.flatMap(
      (data) => data.relationships?.map((link) => link.type) || [],
    ),
    city: values.map((data) => data.custom?.City),
    birthdayMonth: Array.from({ length: 12 }, (_, i) => i + 1),
    phone_sync: ["true", "false"],
    hasPhoto: ["true", "false"],
    hasCustom: values.flatMap((data) => Object.keys(data.custom || {})),
  };
  return (
    <Dialog title={labels[field] || "More Filters"} close={close}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          change(
            Object.fromEntries(
              Object.entries(draft).filter(([, value]) => value),
            ),
          );
          close();
        }}
      >
        <div className={field ? "" : "grid"}>
          {(field ? [field] : Object.keys(choices)).map((key) => (
            <label key={key}>
              {labels[key]}
              <select
                value={draft[key] || ""}
                onChange={(event) =>
                  setDraft({ ...draft, [key]: event.target.value })
                }
              >
                <option value="">Any</option>
                {[
                  ...new Set([...choices[key], draft[key]].filter(Boolean)),
                ].map((value) => (
                  <option key={value} value={value}>
                    {value === "true"
                      ? "Yes"
                      : value === "false"
                        ? "No"
                        : value}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
        {!field &&
          ["starred", "upcoming"].map((key) => (
            <Toggle
              key={key}
              label={labels[key]}
              value={draft[key]}
              toggle={(val) => setDraft({ ...draft, [key]: val ? "true" : "" })}
            />
          ))}
        <footer>
          <button
            type="button"
            onClick={() => {
              change({});
              close();
            }}
          >
            Clear All
          </button>
          <span className="grow" />
          <button type="button" onClick={close}>
            Cancel
          </button>
          <button className="primary">Show Contacts</button>
        </footer>
      </form>
    </Dialog>
  );
}

function Suggestions({ run, refresh, close }) {
  const [text, setText] = useState(""),
    [preview, setPreview] = useState(null);
  function edit(value) {
    setText(value);
    setPreview(null);
  }
  async function upload(file) {
    edit("");
    if (!file) return;
    if (file.size > 16384) throw Error("Choose a Smaller Proposal File");
    edit(await file.text());
  }
  async function review() {
    setPreview(await request("/api/proposals/preview", "POST", { text }));
  }
  async function apply() {
    await request("/api/proposals/apply", "POST", { text, confirmed: true });
    refresh();
    close();
  }
  return (
    <>
      <p>
        Choose a Saved MCP Proposal or Paste Its JSON Below. Only Approved
        Contacts and Fields Can Be Changed.
      </p>
      <label>
        Proposal File
        <input
          type="file"
          accept=".json,application/json"
          onChange={(event) => run(() => upload(event.target.files[0]))}
        />
      </label>
      <label>
        Proposal JSON
        <textarea
          rows={3}
          value={text}
          spellCheck="false"
          onChange={(event) => edit(event.target.value)}
        />
      </label>
      {!preview ? (
        <footer>
          <button
            className="primary"
            disabled={!text.trim()}
            onClick={() => run(review)}
          >
            Preview Changes
          </button>
        </footer>
      ) : (
        <>
          <h3>{preview.name}</h3>
          <p>
            Review Each Replacement. Lists and Custom Fields Are Replaced in
            Full.
          </p>
          {Object.entries(preview.changes).map(([key, value]) => (
            <section className="banner" key={key}>
              <h4>{key}</h4>
              <div className="grid">
                <div>
                  <b>Current</b>
                  <p>{JSON.stringify(preview.current[key] ?? null)}</p>
                </div>
                <div>
                  <b>Unverified Suggestion</b>
                  <p>{JSON.stringify(value)}</p>
                </div>
              </div>
            </section>
          ))}
          <footer>
            <button onClick={close}>Dismiss</button>
            <button className="primary" onClick={() => run(apply)}>
              Apply Changes
            </button>
          </footer>
        </>
      )}
    </>
  );
}
