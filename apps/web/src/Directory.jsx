import React, { useState } from "react";
import {
  Users,
  Phone,
  Mail,
  MapPin,
  Heart,
  Cake,
  Globe,
  Paperclip,
  Pencil,
  Plus,
  Archive,
  Undo2,
  Unlink,
} from "lucide-react";
import {
  Avatar,
  Dialog,
  Icon,
  Actions,
  Favorite,
  Tags,
  Tabs,
  Toggle,
  Close,
  job,
} from "./shared";
import { AddRelation } from "./Editor";

function describe(link, people) {
  if (!link) return "";
  return [link.type, link.name || people.get(link.id)?.data.name]
    .filter(Boolean)
    .join(" · ");
}
function Graph({ records, open, small = false }) {
  const [page, setPage] = useState(0);
  const size = small || matchMedia("(max-width: 600px)").matches ? 6 : 12;
  const group = records.slice(page * size, page * size + size);
  const center = small ? records[0] : null;
  const nodes = (
    small ? records.slice(1 + page * size, 1 + (page + 1) * size) : group
  ).map((record, index, array) => {
    const angle = (2 * Math.PI * (index + 0.5)) / array.length;
    return {
      record,
      x: 50 + 36 * Math.cos(angle),
      y: 50 + 36 * Math.sin(angle),
    };
  });
  const edges = [];
  for (const node of nodes) {
    edges.push([node, { x: 50, y: 50 }, !small]);
    if (!small)
      for (const link of node.record.data.relationships || []) {
        const destination = nodes.find((item) => item.record.id === link.id);
        if (destination) edges.push([node, destination, false]);
      }
  }
  const pages = Math.ceil((records.length - (small ? 1 : 0)) / size);
  return (
    <>
      <div className={"graph " + (small ? "small" : "")}>
        <svg aria-hidden>
          {edges.map(([a, b, dashed], i) => (
            <line
              key={i}
              x1={a.x + "%"}
              y1={a.y + "%"}
              x2={b.x + "%"}
              y2={b.y + "%"}
              stroke={dashed ? "var(--line)" : "var(--accent)"}
              strokeWidth="2"
              strokeDasharray={dashed ? "4 5" : ""}
            />
          ))}
        </svg>
        <span className="center">
          {center ? <Avatar record={center} size={50} /> : "You"}
        </span>
        {nodes.map(({ record, x, y }, i) => (
          <button
            key={i}
            className="node"
            disabled={!record.id}
            style={{ top: y + "%", left: x + "%" }}
            onClick={() => open(record.id)}
          >
            <Avatar record={record} size={small ? 38 : 48} />
            <span>{record.data.name}</span>
            {small && <small>{record.type}</small>}
          </button>
        ))}
      </div>
      {pages > 1 && (
        <footer>
          <button disabled={!page} onClick={() => setPage(page - 1)}>
            Previous
          </button>
          {page + 1} / {pages}
          <button
            disabled={page + 1 >= pages}
            onClick={() => setPage(page + 1)}
          >
            Next
          </button>
        </footer>
      )}
    </>
  );
}
export function Directory({
  records,
  people,
  view,
  open,
  update,
  selected,
  toggle,
  sort,
  pin,
}) {
  const ordered = [...records].sort(
    (a, b) =>
      a.data.name.localeCompare(b.data.name) * (sort === "A to Z" ? 1 : -1),
  );
  if (view === "Relationships")
    return (
      <section className="panel">
        <Graph records={ordered} open={open} />
        <p className="legend">
          Solid Lines Connect Linked Contacts on This Page. Dotted Lines Connect
          You to Each Contact.
        </p>
      </section>
    );
  const cards = view === "Cards";
  const groups = pin
    ? [
        ["Starred", ordered.filter((r) => r.data.starred)],
        ["Everyone", ordered.filter((r) => !r.data.starred)],
      ]
    : [["Everyone", ordered]];
  return (
    <section className={cards ? "cards" : "panel list"}>
      {!cards && (
        <div className="columns headings">
          <span>Name</span>
          <span>Phone</span>
          <span>Email</span>
          <span>Work</span>
          <span>Relationship</span>
          <span>Labels</span>
        </div>
      )}
      {groups.map(
        ([title, items]) =>
          items.length > 0 && (
            <React.Fragment key={title}>
              <h4 className={title === "Starred" ? "star-heading" : ""}>
                {title}
                {title === "Everyone" && " · " + items.length}
              </h4>
              <div className={cards ? "deck" : ""}>
                {items.map((record, index) => {
                  const { id, data } = record,
                    relation = describe(data.relationships?.[0], people);
                  const letter = data.name[0]?.toUpperCase();
                  return (
                    <React.Fragment key={id}>
                      {!cards &&
                        title === "Everyone" &&
                        letter !==
                          items[index - 1]?.data.name[0]?.toUpperCase() && (
                          <h4 className="mobile">{letter}</h4>
                        )}
                      <article
                        className={
                          (cards ? "panel card" : "person") +
                          (selected.includes(id) ? " selected" : "")
                        }
                      >
                        <button
                          className={cards ? "profile" : "columns"}
                          onClick={() => open(id)}
                          aria-label={"Open " + data.name}
                        >
                          <span className="identity">
                            <Avatar record={record} size={cards ? 72 : 34} />
                            <span>
                              {data.name}
                              <small className="mobile">
                                {relation || job(data) || data.numbers?.[0]}
                              </small>
                            </span>
                          </span>
                          {!cards && (
                            <>
                              <span>{data.numbers?.[0]}</span>
                              <span>{data.custom?.Email}</span>
                            </>
                          )}
                          <span>{job(data)}</span>
                          <span>
                            {relation && (
                              <>
                                <Users />
                                {relation}
                              </>
                            )}
                          </span>
                          <Tags data={data} />
                        </button>
                        {cards && <Actions compact data={data} />}
                        <input
                          className="select"
                          type="checkbox"
                          aria-label={"Select " + data.name}
                          checked={selected.includes(id)}
                          onChange={() => toggle(id)}
                        />
                        <Favorite record={record} update={update} />
                      </article>
                    </React.Fragment>
                  );
                })}
              </div>
            </React.Fragment>
          ),
      )}
    </section>
  );
}

function Item({ label, children, symbol: Symbol = Heart }) {
  if (!children) return null;
  return (
    <div className="item">
      <Symbol />
      <div>
        {children}
        <small>{label}</small>
      </div>
    </div>
  );
}
export function Detail({
  record,
  links,
  people,
  open,
  close,
  edit,
  save,
  update,
}) {
  const { data } = record;
  const [tab, setTab] = useState("Overview"),
    [adding, setAdding] = useState(false);
  const linked = links.map((link) => ({
    ...(people.get(link.id) || {
      id: link.missing ? undefined : link.id,
      data: { name: link.name || "Missing Contact" },
    }),
    type: link.type,
  }));
  return (
    <Dialog kind="drawer" title={data.name} close={close}>
      <header>
        <Close close={close} />
        <span className="grow" />
        <Favorite record={record} update={update} />
        <button className="ink" onClick={edit}>
          <Pencil />
          Edit
        </button>
        <Icon
          name={data.archived ? "Restore" : "Archive"}
          onClick={() => update(record, { archived: !data.archived })}
        >
          {data.archived ? <Undo2 /> : <Archive />}
        </Icon>
      </header>
      <div className="detail">
        <div className="intro row">
          <Avatar record={record} size={86} />
          <div>
            <h1>{data.name}</h1>
            <p>{job(data)}</p>
            <Tags data={data} />
          </div>
        </div>
        <Actions data={data} />
        <Tabs
          options={["Overview", "Relationships", "Notes and Files"]}
          value={tab}
          change={setTab}
        />
        {tab === "Overview" && (
          <>
            {(data.numbers?.length > 0 ||
              data.custom?.Email ||
              data.custom?.City ||
              data.profiles?.length > 0) && <h4>Contact</h4>}
            <div className="grid">
              {data.numbers?.map((number, i) => (
                <Item key={i} symbol={Phone} label="Phone">
                  {number}
                </Item>
              ))}
              <Item label="Email" symbol={Mail}>
                {data.custom?.Email}
              </Item>
              <Item label="City" symbol={MapPin}>
                {data.custom?.City}
              </Item>
              {data.profiles?.map((url, i) => (
                <Item key={i} symbol={Globe} label="Profile Link">
                  <a href={url} target="_blank" rel="noreferrer">
                    {url}
                  </a>
                </Item>
              ))}
            </div>
            {(data.met || links.length > 0) && (
              <h4>How You Know {data.name.split(" ")[0]}</h4>
            )}
            <div className="grid">
              <Item label="Where Met" symbol={Users}>
                {data.met}
              </Item>
              {links.map((link, i) => (
                <Item key={i} label="Relationship">
                  {describe(link, people)}
                </Item>
              ))}
            </div>
            {(Object.keys(data.dates || {}).length > 0 ||
              Object.keys(data.custom || {}).some(
                (key) => !["Email", "City"].includes(key),
              ) ||
              data.likes?.length > 0 ||
              data.dislikes?.length > 0) && <h4>About</h4>}
            <div className="grid">
              {Object.entries(data.dates || {}).map(([label, value]) => (
                <Item key={label} label={label} symbol={Cake}>
                  {value}
                </Item>
              ))}
              {Object.entries(data.custom || {})
                .filter(([key]) => !["Email", "City"].includes(key))
                .map(([key, val]) => (
                  <Item key={key} label={key}>
                    {val}
                  </Item>
                ))}
              <Item label="Likes">{data.likes?.join(", ")}</Item>
              <Item label="Dislikes">{data.dislikes?.join(", ")}</Item>
            </div>
            <Toggle
              label="Phone Sync"
              value={data.phone_sync}
              toggle={(phone_sync) => update(record, { phone_sync })}
              description="Share Name, Numbers and Photo on the Next Sync"
            />
          </>
        )}
        {tab === "Relationships" && (
          <>
            {linked.length > 0 && (
              <Graph records={[record, ...linked]} open={open} small />
            )}
            <div className="row">
              <h4 className="grow">{links.length} People</h4>
              <button onClick={() => setAdding(true)}>
                <Plus />
                Add Relationship
              </button>
            </div>
            {linked.map((person, index) => (
              <div className="row link" key={index}>
                <Avatar record={person} />
                <div className="grow">
                  {person.data.name}
                  <small>{person.type}</small>
                </div>
                {person.id ? (
                  <button onClick={() => open(person.id)}>Open</button>
                ) : (
                  <small>Name Only</small>
                )}
                <Icon
                  name="Remove Relationship"
                  onClick={() => {
                    if (confirm("Remove This Relationship?"))
                      update(record, {
                        relationships: data.relationships.filter(
                          (_, i) => index !== i,
                        ),
                      });
                  }}
                >
                  <Unlink />
                </Icon>
              </div>
            ))}
          </>
        )}
        {tab === "Notes and Files" && (
          <>
            <p className="notes">{data.notes || "No Notes Yet"}</p>
            {[...(data.photos || []), ...(data.attachments || [])].map(
              (file, i) => (
                <p key={i}>
                  <a
                    href={"data:application/octet-stream;base64," + file.data}
                    download={file.name}
                  >
                    <Paperclip />
                    {file.name}
                  </a>
                </p>
              ),
            )}
          </>
        )}
      </div>
      {adding && (
        <AddRelation
          people={[...people.values()]}
          record={record}
          save={save}
          close={() => setAdding(false)}
        />
      )}
    </Dialog>
  );
}
