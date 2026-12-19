import React, { useState } from "react";
import { ImagePlus, Plus, Trash2 } from "lucide-react";
import { Dialog, Icon, Toggle } from "./shared";

async function media(file) {
  if (file.size > 16 * 1024 * 1024) throw Error("Choose a Smaller File");
  const data = await new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.split(",")[1]);
    reader.onerror = () => reject(Error("Cannot Read File"));
    reader.readAsDataURL(file);
  });
  return {
    name: file.name,
    mime: file.type || "application/octet-stream",
    data,
  };
}
const known = ["Email", "City", "First Met", "Gift Ideas"];
export function Editor({ record, save, close }) {
  const original = record?.data || {};
  const [first, ...last] = original.name?.split(" ") || [""];
  const [extra, setExtra] = useState(!!record),
    [sync, setSync] = useState(original.phone_sync);
  const [custom, setCustom] = useState(
    Object.entries(original.custom || {}).filter(
      ([key]) => !known.includes(key),
    ),
  );
  const [photos, setPhotos] = useState(original.photos || []),
    [choose, setChoose] = useState(false);
  const [files, setFiles] = useState(original.attachments || []),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const title = record ? "Edit " + original.name : "New Contact";
  async function upload(file, photo) {
    if (!file) return;
    setBusy(true);
    setError("");
    try {
      const item = await media(file);
      if (photo) {
        setPhotos([item, ...photos.slice(1)]);
        setChoose(false);
      } else setFiles([...files, item]);
    } catch (reason) {
      setError(reason.message);
    } finally {
      setBusy(false);
    }
  }
  async function submit(event) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const touched = (label) => {
      const element = event.currentTarget.elements.namedItem(label);
      return element.value !== element.defaultValue;
    };
    const read = (key) => form.get(key)?.trim();
    const list = (key, separator = "\n") =>
      read(key)
        ?.split(separator)
        .map((entry) => entry.trim())
        .filter(Boolean) || [];
    const fields = Object.fromEntries(custom);
    if (
      custom.some(
        ([key, val]) => !key.trim() || !val.trim() || known.includes(key),
      ) ||
      Object.keys(fields).length !== custom.length
    ) {
      setError("Use Unique Custom Field Names and Enter a Value");
      return;
    }
    for (const key of known)
      if (read(key))
        fields[key] = touched(key) ? read(key) : original.custom?.[key];
    const dates = { ...original.dates };
    if (read("Birthday")) dates.Birthday = read("Birthday");
    else delete dates.Birthday;
    const name = [read("First Name"), read("Last Name")]
      .filter(Boolean)
      .join(" ");
    const data = {
      name,
      work: read("Job Title"),
      employer: read("Company"),
      met: read("Where Met"),
      notes: form.get("Notes"),
      tags: list("Labels", ","),
      numbers: list("Phone"),
      likes: list("Likes"),
      dislikes: list("Dislikes"),
      profiles: list("Profile Links"),
      photos,
      attachments: files,
      custom: fields,
      dates,
      phone_sync: sync,
    };
    const changes = {};
    const sources = {
      name: ["First Name", "Last Name"],
      work: ["Job Title"],
      employer: ["Company"],
      met: ["Where Met"],
      notes: ["Notes"],
      tags: ["Labels"],
      numbers: ["Phone"],
      likes: ["Likes"],
      dislikes: ["Dislikes"],
      profiles: ["Profile Links"],
      dates: ["Birthday"],
    };
    for (let [key, val] of Object.entries(data)) {
      if (record && sources[key] && !sources[key].some(touched)) continue;
      if (
        key !== "name" &&
        (!val || !Object.keys(val).length) &&
        typeof val !== "boolean"
      )
        val = undefined;
      if (
        key === "custom" &&
        Object.keys(fields).length ===
          Object.keys(original.custom || {}).length &&
        Object.entries(fields).every(([k, v]) => original.custom?.[k] === v)
      )
        continue;
      if (JSON.stringify(val) !== JSON.stringify(original[key]))
        changes[key] = val ?? null;
    }
    if (!Object.keys(changes).length) {
      close();
      return;
    }
    setBusy(true);
    setError("");
    try {
      await save(changes);
    } catch (reason) {
      setError(reason.message);
    } finally {
      setBusy(false);
    }
  }
  function input(label, value, type = "text") {
    const props = { name: label, defaultValue: value ?? "" };
    return (
      <label>
        {label}
        {type === "lines" ? (
          <textarea {...props} rows={2} />
        ) : (
          <input {...props} type={type} required={label === "First Name"} />
        )}
      </label>
    );
  }
  return (
    <Dialog close={close} title={title} kind={record ? "drawer" : "create"}>
      <form onSubmit={submit}>
        {record && (
          <header>
            <h2>{title}</h2>
            <button type="button" onClick={close}>
              Cancel
            </button>
            <button className="primary" disabled={busy}>
              Save
            </button>
          </header>
        )}
        <fieldset disabled={busy}>
          <div className="row">
            <button
              className="photo"
              type="button"
              aria-label="Choose Photo"
              onClick={() => setChoose(true)}
            >
              {photos[0] ? (
                <img
                  alt=""
                  src={"data:" + photos[0].mime + ";base64," + photos[0].data}
                />
              ) : (
                <ImagePlus />
              )}
            </button>
            <div className="grid grow">
              {input("First Name", first)}
              {input("Last Name", last.join(" "))}
            </div>
          </div>
          <div className="grid">
            {input("Phone", original.numbers?.join("\n"), "lines")}
            {input("Email", original.custom?.Email)}
            {input("Company", original.employer)}
            {input("Where Met", original.met)}
            {input("Job Title", original.work)}
            {input("Labels", original.tags?.join(", "))}
          </div>
          <Toggle
            label="Phone Sync"
            value={sync}
            toggle={setSync}
            description="Share Name, Numbers and Photo With Your Phone"
          />
          <div hidden={!extra}>
            <div className="grid">
              {known.slice(1).map((key) => (
                <React.Fragment key={key}>
                  {input(key, original.custom?.[key])}
                </React.Fragment>
              ))}
              {input("Birthday", original.dates?.Birthday, "date")}
              {input("Likes", original.likes?.join("\n"), "lines")}
              {input("Dislikes", original.dislikes?.join("\n"), "lines")}
            </div>
            {input("Profile Links", original.profiles?.join("\n"), "lines")}
            {input("Notes", original.notes, "lines")}
            <small>
              Enter One Phone Number, Preference or Link per Line. Separate
              Labels With Commas.
            </small>
            {custom.map((pair, index) => (
              <div className="row" key={index}>
                {pair.map((value, position) => (
                  <label key={position}>
                    {position ? "Value" : "Field Name"}
                    <input
                      value={value}
                      onChange={(event) =>
                        setCustom(
                          custom.map((entry, i) =>
                            i !== index
                              ? entry
                              : entry.map((text, j) =>
                                  j === position ? event.target.value : text,
                                ),
                          ),
                        )
                      }
                    />
                  </label>
                ))}
                <Icon
                  name="Remove Field"
                  onClick={() =>
                    setCustom(custom.filter((_, i) => i !== index))
                  }
                >
                  <Trash2 />
                </Icon>
              </div>
            ))}
            <button
              type="button"
              onClick={() => setCustom([...custom, ["", ""]])}
            >
              <Plus />
              Custom Field
            </button>
            <label>
              Attach a File
              <input
                type="file"
                onChange={(event) => upload(event.target.files[0], false)}
              />
            </label>
            {files.map((file, i) => (
              <div key={i} className="row">
                {file.name}
                <Icon
                  name="Remove File"
                  onClick={() =>
                    setFiles(files.filter((_, index) => index !== i))
                  }
                >
                  <Trash2 />
                </Icon>
              </div>
            ))}
          </div>
        </fieldset>
        {error && <p role="alert">{error}</p>}
        <footer>
          <button type="button" onClick={() => setExtra(!extra)}>
            {extra ? "Fewer Fields" : "More Fields"}
          </button>
          <span className="grow" />
          {!record && (
            <>
              <button type="button" onClick={close}>
                Cancel
              </button>
              <button className="primary" disabled={busy}>
                Save Contact
              </button>
            </>
          )}
        </footer>
      </form>
      {choose && (
        <Dialog title="Choose Photo" close={() => setChoose(false)}>
          <label>
            Choose a Local Photo
            <input
              type="file"
              accept="image/jpeg,image/png,image/webp"
              onChange={(event) => upload(event.target.files[0], true)}
            />
          </label>
          {error && <p role="alert">{error}</p>}
          {!!photos.length && (
            <button
              onClick={() => {
                setPhotos(photos.slice(1));
                setChoose(false);
              }}
            >
              Remove Photo
            </button>
          )}
        </Dialog>
      )}
    </Dialog>
  );
}

export function AddRelation({ people, record, save, close }) {
  const [person, setPerson] = useState(""),
    [type, setType] = useState("Friend"),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const target = people.find((item) => item.id === person);
  async function submit(event) {
    event.preventDefault();
    setBusy(true);
    const link = {
      type,
      ...(target
        ? { id: person }
        : { name: event.target.elements.external.value }),
    };
    try {
      await save({
        relationships: [...(record.data.relationships || []), link],
      });
      close();
    } catch (reason) {
      setError(reason.message);
    } finally {
      setBusy(false);
    }
  }
  return (
    <Dialog title="Add Relationship" close={close}>
      <form onSubmit={submit}>
        <label>
          Person
          <select
            value={person}
            onChange={(event) => setPerson(event.target.value)}
          >
            <option value="">Name Only</option>
            {people
              .filter((item) => item.id !== record.id)
              .map((item) => (
                <option value={item.id} key={item.id}>
                  {item.data.name} {item.data.employer}
                </option>
              ))}
          </select>
        </label>
        {!target && (
          <label>
            Name
            <input name="external" required />
          </label>
        )}
        <label>
          Relationship
          <input
            required
            value={type}
            onChange={(event) => setType(event.target.value)}
          />
        </label>
        <div className="wrap">
          {[
            "Spouse",
            "Partner",
            "Parent",
            "Child",
            "Sibling",
            "Friend",
            "Manager",
            "Introduced By",
          ].map((option) => (
            <button
              type="button"
              key={option}
              aria-pressed={option === type}
              onClick={() => setType(option)}
            >
              {option}
            </button>
          ))}
        </div>
        <p>This Link Will Appear on {record.data.name}’s Record.</p>
        {error && <p role="alert">{error}</p>}
        <footer>
          <button type="button" onClick={close}>
            Cancel
          </button>
          <button className="primary" disabled={busy}>
            Add Relationship
          </button>
        </footer>
      </form>
    </Dialog>
  );
}
