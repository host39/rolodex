import React, { useEffect, useState, useRef } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import "@fontsource-variable/outfit";
import {
  Search,
  Sparkles,
  Ellipsis,
  Settings as Gear,
  ArrowUpDown,
  Archive,
  Lock,
  Plus,
  List,
  Columns3,
  Star,
  Cake,
  Tag,
  Heart,
  SlidersHorizontal,
  ChevronDown,
  Users,
  Keyboard,
  ArrowLeft,
  X,
  FileUp,
  UserRound,
  Waypoints,
} from "lucide-react";
import { request, path, Icon, Dialog, Close } from "./shared";
import { Directory, Detail } from "./Directory";
import { Editor } from "./Editor";
import { Settings, Transfer, Filters, Review, labels } from "./Tools";
import "./style.css";

function Unlock({ ready }) {
  const [message, setMessage] = useState(""),
    [busy, setBusy] = useState(false);
  async function unlock(event) {
    event.preventDefault();
    setBusy(true);
    try {
      const { unlocked } = await request("/api/session", "POST", {
        code: event.target.elements.code.value,
      });
      ready(unlocked);
    } catch (reason) {
      setMessage(reason.message);
    } finally {
      setBusy(false);
    }
  }
  return (
    <main className="locked">
      <form className="panel" onSubmit={unlock}>
        <img src="/icon.svg" width="60" alt="" />
        <h1>Unlock Rolodex</h1>
        <p>Enter the Local Code Shown in Your Terminal.</p>
        <label>
          Unlock Code
          <input
            type="password"
            required
            name="code"
            autoComplete="off"
            autoFocus
          />
        </label>
        {message && <p role="alert">{message}</p>}
        <button className="primary" disabled={busy}>
          Unlock
        </button>
      </form>
    </main>
  );
}

const views = { List, Cards: Columns3, Relationships: Waypoints };
function App({ prefs, set, lock }) {
  const [mode, setMode] = useState(""),
    [menu, setMenu] = useState(false),
    [archived, setArchived] = useState(false),
    [query, setQuery] = useState(""),
    [filters, setFilters] = useState({}),
    [field, setField] = useState("");
  const [results, setResults] = useState([]),
    [all, setAll] = useState([]),
    [loading, setLoading] = useState(true),
    [error, setError] = useState(""),
    [revision, bump] = useState(0);
  const [record, setRecord] = useState(null),
    [links, setLinks] = useState([]),
    [selection, select] = useState([]),
    [pairs, setPairs] = useState([]),
    [dismiss, setDismiss] = useState(""),
    [reviewError, setReviewError] = useState("");
  const [notice, notify] = useState(""),
    [busy, setBusy] = useState(false);
  const search = useRef(),
    more = useRef(),
    opening = useRef(0);
  const people = new Map(all.map((item) => [item.id, item]));
  const refresh = () => bump((value) => value + 1);
  const show = (mode) => {
    opening.current++;
    setMenu(false);
    setMode(mode);
    notify("");
  };
  const close = () => show("");
  const reviewKey = JSON.stringify(pairs);
  const clear = () => {
    setFilters({});
    setQuery("");
  };
  function find(key) {
    setField(key);
    show("filters");
  }
  function archive(value) {
    setArchived(value);
    setAll([]);
    setResults([]);
    clear();
    close();
  }
  function remove(key) {
    const next = { ...filters };
    delete next[key];
    setFilters(next);
  }
  function toggle(key) {
    if (filters[key]) remove(key);
    else setFilters({ ...filters, [key]: "true" });
  }
  function toggleSelection(id) {
    select(
      selection.includes(id)
        ? selection.filter((item) => item !== id)
        : [...selection, id],
    );
  }
  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError("");
    select([]);
    const timer = setTimeout(
      async () => {
        try {
          const params = new URLSearchParams({ ...filters, archived });
          if (query || filters.q)
            params.set("q", [filters.q, query].filter(Boolean).join(" "));
          const { records } = await request(
            "/api/contacts?" + params,
            "GET",
            undefined,
            controller.signal,
          );
          if (!controller.signal.aborted) {
            setResults(records);
            if (!query && !Object.keys(filters).length) setAll(records);
          }
        } catch (reason) {
          if (!controller.signal.aborted) setError(reason.message);
        } finally {
          if (!controller.signal.aborted) setLoading(false);
        }
      },
      query ? 250 : 0,
    );
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [archived, query, filters, revision]);
  useEffect(() => {
    const controller = new AbortController();
    setReviewError("");
    setPairs([]);
    if (!archived)
      request("/api/duplicates", "GET", undefined, controller.signal)
        .then((result) => {
          if (!controller.signal.aborted) setPairs(result.pairs);
        })
        .catch((reason) => {
          if (!controller.signal.aborted) setReviewError(reason.message);
        });
    return () => controller.abort();
  }, [revision, archived]);
  useEffect(() => {
    const outside = (event) => {
      if (!more.current?.contains(event.target)) setMenu(false);
    };
    const keys = (event) => {
      if (mode) return;
      if (event.key === "Escape") {
        setMenu(false);
        select([]);
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        search.current.focus();
      }
      if (
        event.target.matches("input,textarea,select") ||
        event.ctrlKey ||
        event.metaKey ||
        event.altKey
      )
        return;
      if (event.key === "n") show("create");
      if (event.key === "?") show("help");
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", keys);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", keys);
    };
  }, [mode]);
  async function open(id) {
    const generation = ++opening.current;
    try {
      const current = await request(path(id));
      const related = current.data.relationships?.length
        ? (await request(path(id) + "/links")).links
        : [];
      if (opening.current === generation) {
        setRecord(current);
        setLinks(related);
        show("detail");
      }
    } catch (reason) {
      if (opening.current === generation) notify(reason.message);
    }
  }
  async function save(target, changes) {
    const generation = opening.current;
    const saved = target
      ? await request(path(target.id), "PATCH", {
          revision: target.revision,
          changes,
        })
      : await request("/api/contacts", "POST", { data: changes });
    refresh();
    setAll((items) => [
      ...items.filter((item) => item.id !== saved.id),
      ...(!saved.data.archived ? [saved] : []),
    ]);
    if (generation !== opening.current) return;
    if ("archived" in changes) {
      close();
      return;
    }
    if (mode === "detail" || mode === "edit" || mode === "create") {
      setRecord(saved);
      show("detail");
      if (!saved.data.relationships?.length) setLinks([]);
      else if (changes.relationships) await open(saved.id);
    }
  }
  async function update(target, changes) {
    if (busy) return;
    setBusy(true);
    try {
      await save(target, changes);
    } catch (reason) {
      notify(reason.message);
    } finally {
      setBusy(false);
    }
  }
  async function bulk() {
    if (
      !confirm(
        (archived ? "Restore " : "Archive ") + selection.length + " Contacts?",
      )
    )
      return;
    setBusy(true);
    let count = 0;
    try {
      for (const id of selection) {
        const item = results.find((record) => record.id === id);
        await request(path(id), "PATCH", {
          revision: item.revision,
          changes: { archived: !archived },
        });
        count++;
      }
    } catch (reason) {
      notify(count + " Saved. " + reason.message);
    } finally {
      refresh();
      setBusy(false);
    }
  }
  const newContact = () => show("create");
  const review = () => show("review");
  const switcher = (
    <div className="switcher">
      {Object.entries(views).map(([name, Symbol]) => (
        <button
          key={name}
          aria-label={name}
          title={name}
          aria-pressed={name === prefs.view}
          onClick={() => set("view", name)}
        >
          <Symbol />
          {name === prefs.view && <span>{name}</span>}
        </button>
      ))}
    </div>
  );
  return (
    <>
      <div className="top">
        <h2 className="brand">
          <img alt="" width="34" src="/icon.svg" />
          Rolodex
        </h2>
        <div className="search">
          <Search />
          <input
            ref={search}
            aria-label="Search"
            type="search"
            placeholder="Search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          {!query && <kbd>Ctrl K</kbd>}
          <div className="switcher">
            <button aria-pressed="true" onClick={() => search.current.focus()}>
              <Search />
              Search
            </button>
            <button aria-label="Ask AI" onClick={() => show("ai")}>
              <Sparkles />
              <span>Ask AI</span>
            </button>
          </div>
        </div>
        <span className="grow desktop" />
        <span className="avatar owner">
          <UserRound />
        </span>
        <strong className="desktop">Owner</strong>
        <div ref={more}>
          <Icon name="Menu" onClick={() => setMenu(!menu)} aria-expanded={menu}>
            <Ellipsis />
          </Icon>
          {menu && (
            <nav className="menu panel">
              {[
                ["Settings", Gear, () => show("settings")],
                ["Import and Export", FileUp, () => show("transfer")],
                [
                  archived ? "Contacts" : "Archived",
                  Archive,
                  () => archive(!archived),
                ],
                ["Review", Sparkles, review],
                ["Help and Shortcuts", Keyboard, () => show("help")],
                [
                  "Lock Rolodex",
                  Lock,
                  () => lock().catch((reason) => notify(reason.message)),
                ],
              ].map(([name, Symbol, action]) => (
                <button key={name} onClick={action}>
                  <Symbol />
                  {name}
                </button>
              ))}
            </nav>
          )}
        </div>
      </div>
      <main className="workspace">
        {archived && (
          <div className="row">
            <button onClick={() => archive(false)}>
              <ArrowLeft />
              Contacts
            </button>
            <h2>Archived</h2>
          </div>
        )}
        <div className="toolbar">
          {!archived && (
            <button
              className="primary new"
              aria-label="New Contact"
              onClick={newContact}
            >
              <Plus />
              <span>New Contact</span>
            </button>
          )}
          <div className="pills">
            {[
              ["starred", Star],
              ["upcoming", Cake],
              ["tag", Tag],
              ["met", Users],
              ["relationship", Heart],
            ].map(([key, Symbol], index) => (
              <button
                key={key}
                aria-pressed={!!filters[key]}
                onClick={() => (index < 2 ? toggle(key) : find(key))}
              >
                <Symbol />
                {labels[key]}
                {index >= 2 && <ChevronDown />}
              </button>
            ))}
          </div>
          <button
            className="more"
            aria-label="More Filters"
            onClick={() => find("")}
          >
            <SlidersHorizontal />
            <span>More Filters</span>
          </button>
          <span className="grow" />
          <button
            className="desktop"
            onClick={() =>
              set("sort", prefs.sort === "A to Z" ? "Z to A" : "A to Z")
            }
          >
            <ArrowUpDown />
            {prefs.sort}
          </button>
          {switcher}
        </div>
        {(query || Object.keys(filters).length > 0) && (
          <div className="wrap criteria">
            {Object.entries(filters).map(([key, value]) => (
              <button key={key} onClick={() => remove(key)}>
                {labels[key]} {value === "true" ? "" : value}
                <X />
              </button>
            ))}
            {query && (
              <button
                onClick={() => {
                  setFilters({
                    ...filters,
                    q: [filters.q, query].filter(Boolean).join(" "),
                  });
                  setQuery("");
                }}
              >
                <Plus />
                Use as Filter
              </button>
            )}
            <button onClick={clear}>Clear All</button>
          </div>
        )}
        {prefs.banner && pairs.length > 0 && reviewKey !== dismiss && (
          <div className="banner row">
            <Sparkles />
            <button onClick={review}>
              {pairs.length} Possible Duplicate{pairs.length !== 1 ? "s" : ""}{" "}
              to Review
            </button>
            <span className="grow" />
            <button className="desktop" onClick={review}>
              Review
            </button>
            <Close close={() => setDismiss(reviewKey)} />
          </div>
        )}
        {selection.length > 0 && (
          <div className="banner row">
            {selection.length} Selected
            <span className="grow" />
            <button disabled={busy} onClick={bulk}>
              {archived ? "Restore" : "Archive"}
            </button>
            <Close close={() => select([])} />
          </div>
        )}
        <div className="mobile row">
          <span className="grow">{results.length} Contacts</span>
          {switcher}
        </div>
        {error ? (
          <div className="empty panel">
            <p role="alert">{error}</p>
            <button onClick={refresh}>Retry</button>
          </div>
        ) : loading ? (
          <div className="empty panel" role="status">
            Loading Contacts…
          </div>
        ) : results.length ? (
          <Directory
            records={results}
            people={people}
            view={prefs.view}
            open={open}
            update={update}
            selected={selection}
            toggle={toggleSelection}
            pin={prefs.pin}
            sort={prefs.sort}
          />
        ) : (
          <div className="empty panel">
            <Users />
            <h2>
              {query || Object.keys(filters).length
                ? "No Matching Contacts"
                : archived
                  ? "No Archived Contacts"
                  : "No Contacts Yet"}
            </h2>
            {query || Object.keys(filters).length ? (
              <button onClick={clear}>Clear Filters</button>
            ) : (
              !archived && (
                <button onClick={() => show("transfer")}>
                  Import Contacts
                </button>
              )
            )}
          </div>
        )}
      </main>
      <nav className="bottom mobile">
        <button
          aria-pressed={prefs.view !== "Relationships" && !archived}
          onClick={() => {
            if (archived) archive(false);
            set("view", "List");
          }}
        >
          <Users />
          Contacts
        </button>
        <button
          aria-pressed={prefs.view === "Relationships"}
          onClick={() => set("view", "Relationships")}
        >
          <Waypoints />
          Relationships
        </button>
        <button onClick={review}>
          <Sparkles />
          Review
        </button>
      </nav>
      {mode === "detail" && (
        <Detail
          key={record.id}
          {...{ record, links, people, open, close, update }}
          edit={() => show("edit")}
          save={(changes) => save(record, changes)}
        />
      )}
      {["create", "edit"].includes(mode) && (
        <Editor
          record={mode === "edit" ? record : null}
          save={(changes) => save(mode === "edit" ? record : null, changes)}
          close={() => (mode === "edit" ? show("detail") : close())}
        />
      )}
      {mode === "filters" && (
        <Filters
          {...{ filters, field, close }}
          people={all}
          change={setFilters}
        />
      )}
      {mode === "settings" && (
        <Settings {...{ prefs, set, close }} people={all} />
      )}
      {mode === "transfer" && <Transfer {...{ close, refresh }} />}
      {mode === "review" &&
        (reviewError ? (
          <Dialog title="Review" close={close}>
            <p role="alert">{reviewError}</p>
            <button onClick={refresh}>Retry</button>
          </Dialog>
        ) : (
          <Review {...{ pairs, people, open, refresh, close }} />
        ))}
      {mode === "help" && (
        <Dialog title="Help and Shortcuts" close={close}>
          <p>Search Names, Where You Met, Labels and More.</p>
          {[
            ["Ctrl / ⌘ K", "Search"],
            ["N", "New Contact"],
            ["?", "Keyboard Shortcuts"],
            ["Esc", "Close"],
          ].map(([key, action]) => (
            <div className="setting row" key={key}>
              <kbd>{key}</kbd>
              {action}
            </div>
          ))}
        </Dialog>
      )}
      {mode === "ai" && (
        <Dialog title="Ask AI" close={close}>
          <p>
            No Assistant Is Connected to This Browser. Use Your Connected MCP
            Client or Choose Filters Here.
          </p>
          <button className="primary" onClick={() => find("")}>
            Choose Filters
          </button>
        </Dialog>
      )}
      {notice && (
        <Dialog title="Could Not Complete Action" close={() => notify("")}>
          <p role="alert">{notice}</p>
        </Dialog>
      )}
    </>
  );
}

function Root() {
  const [ready, setReady] = useState(null);
  const [prefs, setPrefs] = useState(() => {
    try {
      return JSON.parse(localStorage.getItem("preferences")) || defaults;
    } catch {
      return defaults;
    }
  });
  function set(key, value) {
    const next = { ...prefs, [key]: value };
    setPrefs(next);
    try {
      localStorage.setItem("preferences", JSON.stringify(next));
    } catch {}
  }
  useEffect(() => {
    const system = matchMedia("(prefers-color-scheme: dark)");
    const apply = () =>
      (document.documentElement.dataset.theme =
        prefs.theme === "System"
          ? system.matches
            ? "Dark"
            : "Light"
          : prefs.theme);
    apply();
    system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [prefs.theme]);
  useEffect(() => {
    const locked = () => setReady(false);
    request("/api/session")
      .then((result) => setReady(result.unlocked))
      .catch(locked);
    window.addEventListener("locked", locked);
    const check = () => {
      if (document.visibilityState === "visible")
        request("/api/session")
          .then((result) => {
            if (!result.unlocked) locked();
          })
          .catch(() => {});
    };
    document.addEventListener("visibilitychange", check);
    const interval = setInterval(check, 60000);
    return () => {
      clearInterval(interval);
      window.removeEventListener("locked", locked);
      document.removeEventListener("visibilitychange", check);
    };
  }, []);
  async function lock() {
    await request("/api/session", "DELETE");
    setReady(false);
  }
  if (ready === null) return null;
  return ready ? (
    <App {...{ prefs, set, lock }} />
  ) : (
    <Unlock ready={setReady} />
  );
}
const defaults = {
  theme: "System",
  view: "List",
  sort: "A to Z",
  pin: true,
  banner: true,
};
createRoot(document.getElementById("root")).render(<Root />);
