import { account, CHANGED, contacts } from "@web/api";
import { CloseButton, IconButton, Popover } from "@web/components/Controls";
import { Dialog } from "@web/components/Dialog";
import { BirthdayBanner } from "@web/contacts/BirthdayBanner";
import { ContactDrawer, type ContactTab } from "@web/contacts/ContactDrawer";
import { Directory, groupContacts } from "@web/contacts/Directory";
import { EmptyList } from "@web/contacts/EmptyList";
import { FilterBar } from "@web/contacts/FilterBar";
import { RelationshipMap } from "@web/contacts/RelationshipMap";
import { ReviewBanner } from "@web/contacts/ReviewBanner";
import { SearchBox, type SearchState } from "@web/contacts/SearchBox";
import { SelectionBar } from "@web/contacts/SelectionBar";
import { SortMenu } from "@web/contacts/SortMenu";
import { AddLabel } from "@web/dialogs/AddLabel";
import { AddRelationship } from "@web/dialogs/AddRelationship";
import { Confirm, type Question } from "@web/dialogs/Confirm";
import { ContactEditor } from "@web/dialogs/ContactEditor";
import { FilterSheet, MoreFilters } from "@web/dialogs/MoreFilters";
import { pairKey, Review } from "@web/dialogs/Review";
import { Shortcuts } from "@web/dialogs/Shortcuts";
import { Transfer } from "@web/dialogs/Transfer";
import { filterHeading, firstName, plural, today } from "@web/format";
import { Archived } from "@web/pages/Archived";
import { PhoneTabs } from "@web/pages/PhoneTabs";
import { Settings } from "@web/pages/Settings";
import { useBack } from "@web/phone";
import { type Preferences, type SetPreference, VIEWS, type View } from "@web/preferences";
import { useShortcuts } from "@web/shortcuts";
import type { Changes, Contact, Duplicate, Filters, Link, StoredLink } from "@web/types";
import { message, useRead, useVault } from "@web/vault";
import {
  Archive,
  CircleHelp,
  CloudOff,
  Columns3,
  Ellipsis,
  List,
  Lock,
  LogOut,
  type LucideIcon,
  Plus,
  Settings as SettingsIcon,
  Upload,
  UserRound,
  Waypoints,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";

const VIEW_ICONS: Record<View, LucideIcon> = {
  List,
  Cards: Columns3,
  Relationships: Waypoints,
};
const PHONE = matchMedia("(max-width: 830px)");

function usePhone() {
  return useSyncExternalStore(
    (changed) => {
      PHONE.addEventListener("change", changed);
      return () => PHONE.removeEventListener("change", changed);
    },
    () => PHONE.matches
  );
}

type Page = "contacts" | "archived" | "settings" | "review";
type Popup = "" | "create" | "edit" | "filters" | "transfer" | "shortcuts" | "label" | "relate";
const CLOSED: SearchState = { text: "", open: false, asking: false };

export function Workspace({
  preferences,
  set,
  lock,
  signOut,
}: {
  preferences: Preferences;
  set: SetPreference;
  lock: () => Promise<void>;
  signOut: () => Promise<void>;
}) {
  const phone = usePhone();
  const [filters, setFilters] = useState<Filters>({});
  const vault = useVault(filters);
  const { result: me } = useRead(account.whoAmI);
  const [page, setPage] = useState<Page>("contacts");
  const [popup, setPopup] = useState<Popup>("");
  const [question, ask] = useState<Question>();
  const [search, setSearch] = useState(CLOSED);
  const [record, setRecord] = useState<Contact>();
  const [tab, setTab] = useState<ContactTab>("Overview");
  const [cursor, setCursor] = useState("");
  const [selected, select] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [drawerError, setDrawerError] = useState("");
  const [pair, setPair] = useState<Duplicate>();
  const [dismissed, dismiss] = useState("");
  const searchInput = useRef<HTMLInputElement>(null);
  const opening = useRef(0);

  // An open contact follows other devices. While someone edits it, saving reports the change.
  const watched = popup ? undefined : record?.id;
  useEffect(() => {
    if (!watched) return;
    const reread = async () => {
      const fresh = await contacts.read(watched).catch(() => undefined);
      if (fresh) setRecord((current) => (current?.id === watched ? fresh : current));
    };
    window.addEventListener(CHANGED, reread);
    return () => window.removeEventListener(CHANGED, reread);
  }, [watched]);

  const { people, results, linksOf, unsent } = vault;
  const { view } = preferences;
  const filtered = Object.keys(filters).length > 0;
  const heading = filtered
    ? `${filterHeading(filters)} · ${results.length.toLocaleString("en")} of ${vault.records.length.toLocaleString("en")}`
    : undefined;
  const pairs = vault.duplicates.filter(
    (pair) =>
      people.has(pair.left) &&
      people.has(pair.right) &&
      !preferences.distinct.includes(pairKey(pair))
  );
  const reviewKey = [
    ...pairs.map(pairKey),
    ...unsent.conflicts.map(({ id }) => id),
    ...vault.fixes.map(({ id, found }) => id + found),
  ].join();
  const shown = groupContacts(results, preferences, heading).flatMap((group) => group.contacts);
  const chosen = selected.flatMap((id) => people.get(id) ?? []);

  const closeDrawer = () => {
    opening.current++;
    setRecord(undefined);
    setPopup("");
  };
  const go = (next: Page) => {
    closeDrawer();
    setSearch(CLOSED);
    select([]);
    setPage(next);
  };
  const applyFilters = (next: Filters) => {
    setPage("contacts");
    setSearch(CLOSED);
    searchInput.current?.blur();
    select([]);
    setFilters(next);
  };
  const attempt = async (action: () => Promise<unknown>) => {
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(message(reason));
      vault.refresh();
    }
  };

  async function open(id: string, then: Popup = "") {
    const turn = ++opening.current;
    setSearch(CLOSED);
    setDrawerError("");
    await attempt(async () => {
      const contact = await contacts.read(id);
      if (turn !== opening.current) return;
      if (record?.id !== id) setTab("Overview");
      if (page === "review") setPage("contacts");
      setCursor(id);
      setRecord(contact);
      setPopup(then);
    });
  }
  /** Saves the open contact. The caller shows a failure, and what was typed stays. */
  async function saveOpen(changes: Changes) {
    if (!record) return;
    const updated = await vault.update(record, changes);
    setRecord((current) => (current?.id === updated.id ? updated : current));
  }
  async function updateOpen(changes: Changes) {
    setDrawerError("");
    try {
      await saveOpen(changes);
    } catch (reason) {
      setDrawerError(message(reason));
    }
  }
  const star = (contact: Contact) => {
    const changes = { starred: !contact.data.starred };
    if (record?.id === contact.id) updateOpen(changes);
    else attempt(() => vault.update(contact, changes));
  };
  const archive = (contact: Contact) =>
    ask({
      title: `Archive ${contact.data.name}?`,
      text: "They Leave Your Everyday List and Your Phone. You Can Restore Them From Archived.",
      action: "Archive",
      run: async () => {
        await vault.update(contact, { archived: true });
        closeDrawer();
      },
    });
  const addTags = (contact: Contact, tags: string[]) => ({
    tags: [...new Set([...(contact.data.tags ?? []), ...tags])],
  });
  const unlink = (link: Link) =>
    ask({
      title: "Remove This Relationship?",
      text: `The Link With ${link.name} Goes Away. Both Contacts Stay.`,
      action: "Remove",
      run: async () => {
        const owner = link.owner === record?.id ? record : people.get(link.owner);
        if (owner?.revision !== link.revision) {
          vault.refresh();
          throw Error("This Contact Just Changed. Cancel and Try Again");
        }
        const links = (owner.data.relationships ?? []).filter((_, index) => index !== link.index);
        const changes = { relationships: links.length ? links : null };
        if (owner === record) await saveOpen(changes);
        else await vault.update(owner, changes);
      },
    });

  /** Stops at the first failure, and leaves the rest selected. */
  const each = (change: (contact: Contact) => Changes) =>
    vault.updateEach(chosen, change, ({ id }) =>
      select((ids) => ids.filter((selectedId) => selectedId !== id))
    );
  const mergeSelected = () => {
    const [left, right] = selected;
    setPair({ left, right, reasons: ["You Chose These Two"] });
    go("review");
  };
  const reviewPairs = pair
    ? [pair, ...pairs.filter((item) => pairKey(item) !== pairKey(pair))]
    : pairs;

  const idle = !record && !popup && !question && page !== "review";
  const move = (step: number) => {
    const index = shown.findIndex(({ id }) => id === cursor);
    const next = shown[Math.min(shown.length - 1, Math.max(0, index + step))];
    if (!next) return;
    setCursor(next.id);
    document.querySelector(`[data-contact="${next.id}"]`)?.scrollIntoView({ block: "nearest" });
  };
  const toggleSelected = (id: string) =>
    select((ids) => (ids.includes(id) ? ids.filter((item) => item !== id) : [...ids, id]));
  const pointed = people.get(cursor);
  const focusSearch = (asking: boolean) => {
    setSearch({ ...search, open: true, asking });
    searchInput.current?.focus();
  };
  const show = (next: View) => {
    set("view", next);
    go("contacts");
  };
  useShortcuts(
    {
      "ctrl+k": () => focusSearch(false),
      "ctrl+j": () => focusSearch(true),
      c: () => setPopup("create"),
      "?": () => setPopup("shortcuts"),
      "v l": () => show("List"),
      "v c": () => show("Cards"),
      "v r": () => show("Relationships"),
      "g r": () => go("review"),
      j: () => move(1),
      k: () => move(-1),
      enter: () => pointed && open(pointed.id),
      x: () => pointed && toggleSelected(pointed.id),
      s: () => pointed && star(pointed),
      escape: () => select([]),
      e: () => pointed && open(pointed.id, "edit"),
      l: () => pointed && open(pointed.id, "label"),
      r: () => pointed && open(pointed.id, "relate"),
      "shift+a": () => pointed && archive(pointed),
    },
    idle
  );
  useShortcuts(
    {
      e: () => setPopup("edit"),
      l: () => setPopup("label"),
      r: () => setPopup("relate"),
      s: () => record && star(record),
      "shift+a": () => record && archive(record),
    },
    Boolean(record) && !popup && !question
  );

  // Deleting, merging or a change on another device can remove a selected contact.
  useEffect(() => {
    select((ids) => (ids.every((id) => people.has(id)) ? ids : ids.filter((id) => people.has(id))));
  }, [people]);

  const changeSearch = useCallback((state: SearchState) => setSearch(state), []);
  const switcher = (options: readonly View[]) => (
    <nav className="switcher" aria-label="View">
      {options.map((name) => {
        const Icon = VIEW_ICONS[name];
        return (
          <button
            type="button"
            key={name}
            aria-label={name}
            title={name}
            aria-pressed={name === view}
            onClick={() => set("view", name)}
          >
            <Icon />
            {name === view && <span className="desktop-only">{name}</span>}
          </button>
        );
      })}
    </nav>
  );
  const reviewContent = (
    <Review
      key={pair ? pairKey(pair) : "all"}
      conflicts={unsent.conflicts}
      pairs={reviewPairs}
      fixes={vault.fixes}
      people={people}
      open={open}
      edit={(id) => open(id, "edit")}
      update={vault.updateEach}
      distinct={(item) => {
        set("distinct", [...new Set([...preferences.distinct, pairKey(item)])]);
        setPair(undefined);
      }}
      refresh={() => {
        setPair(undefined);
        vault.refresh();
      }}
    />
  );
  const leavePage = () => {
    setPair(undefined);
    go("contacts");
  };
  useBack(filtered, () => setFilters({}));
  useBack(view === "Relationships", () => show("List"));
  useBack(page !== "contacts", leavePage);
  useBack(selected.length > 0, () => select([]));
  const reviews = pairs.length + unsent.conflicts.length + vault.fixes.length;
  const askSignOut = () =>
    ask({
      title: "Sign Out of This Device?",
      text: unsent.count
        ? `${plural(unsent.count, "Change")} Did Not Reach the Server Yet and Would Be Lost. Connect First to Keep Them.`
        : "Its Encrypted Copy of Your Contacts Is Deleted. The Server Keeps Them.",
      action: "Sign Out",
      danger: unsent.count > 0,
      run: signOut,
    });
  const menu: [string, LucideIcon, () => void][] = [
    ["Settings", SettingsIcon, () => go("settings")],
    ["Import and Export", Upload, () => setPopup("transfer")],
    ["Archived", Archive, () => go("archived")],
    ["Help and Shortcuts", CircleHelp, () => setPopup("shortcuts")],
    ["Lock Rolodex", Lock, () => attempt(lock)],
    ["Sign Out", LogOut, askSignOut],
  ];
  const directory = page === "contacts" || (page === "review" && !phone);

  function content() {
    if (vault.error || vault.loading || !results.length)
      return (
        <EmptyList
          {...{ vault, filtered }}
          clear={() => setFilters({})}
          create={() => setPopup("create")}
          bring={() => setPopup("transfer")}
        />
      );
    if (view === "Relationships")
      return <RelationshipMap contacts={results} {...{ linksOf, open, phone }} />;
    return (
      <Directory
        contacts={results}
        linksOf={linksOf}
        preferences={preferences}
        heading={heading}
        cursor={record?.id ?? cursor}
        selected={selected}
        toggleSelected={toggleSelected}
        open={open}
        edit={(id) => open(id, "edit")}
        star={star}
        archive={archive}
      />
    );
  }

  return (
    <div className={selected.length ? "app selecting" : "app"}>
      <header className="top">
        <button type="button" className="brand desktop-only" onClick={() => applyFilters({})}>
          <img alt="" width="34" height="34" src="/icon.svg" />
          Rolodex
        </button>
        <SearchBox
          input={searchInput}
          state={search}
          change={changeSearch}
          overview={vault}
          linksOf={linksOf}
          open={(contact) => open(contact.id)}
          apply={applyFilters}
          chooseFilters={() => {
            setPage("contacts");
            setPopup("filters");
          }}
        />
        <span className="grow desktop-only" />
        <span className="avatar owner">
          <UserRound />
        </span>
        <strong className="desktop-only">{me?.username}</strong>
        <Popover
          className="menu"
          button={(props) => (
            <IconButton name="Menu" {...props}>
              <Ellipsis />
            </IconButton>
          )}
        >
          {(hide) =>
            menu.map(([name, Icon, action]) => (
              <button
                type="button"
                key={name}
                className="menu-item"
                onClick={() => {
                  hide();
                  action();
                }}
              >
                <Icon />
                {name}
              </button>
            ))
          }
        </Popover>
      </header>

      {error && (
        <div className="notice" role="alert">
          <span className="grow">{error}</span>
          <CloseButton close={() => setError("")} />
        </div>
      )}

      {page === "settings" && (
        <Settings
          {...{ vault, preferences, set, ask, askSignOut }}
          isAdministrator={me?.isAdministrator ?? false}
          back={() => go("contacts")}
          showSynced={() => applyFilters({ phone_sync: ["true"] })}
        />
      )}
      {page === "archived" && (
        <Archived back={() => go("contacts")} ask={ask} changed={vault.refresh} />
      )}
      {page === "review" && phone && (
        <main className="page">
          <title>Rolodex | Review</title>
          <h1>Review</h1>
          <p>Nothing Changes Until You Choose</p>
          {reviewContent}
        </main>
      )}
      {directory && (
        <main className="contacts">
          <title>{record ? `Rolodex | ${record.data.name}` : "Rolodex"}</title>
          <h1 className={view === "Relationships" ? "phone-only" : "hidden"}>
            {view === "Relationships" ? "Relationships" : "Contacts"}
          </h1>
          {view === "Relationships" && (
            <p className="phone-only map-hint">Tap Anyone to See Their Links</p>
          )}
          <div className="toolbar">
            <button
              type="button"
              className="new-contact"
              aria-label="New Contact"
              onClick={() => setPopup("create")}
            >
              <Plus />
              <span className="desktop-only">New Contact</span>
            </button>
            <FilterBar
              filters={filters}
              change={(next) => {
                select([]);
                setFilters(next);
              }}
              overview={vault}
              phone={phone}
              more={() => setPopup("filters")}
            />
            <SortMenu {...{ preferences, set }} />
            <span className="desktop-only">{switcher(VIEWS)}</span>
          </div>
          <div className={view === "List" && results.length ? "sheet panel" : "sheet"}>
            {view !== "Relationships" &&
              !filtered &&
              preferences.birthdayReminders >= 0 &&
              preferences.remindedOn !== today() && (
                <BirthdayBanner
                  days={preferences.birthdayReminders}
                  records={vault.records}
                  open={open}
                  dismiss={() => set("remindedOn", today())}
                />
              )}
            {view === "List" &&
              preferences.reviewBanner &&
              !filtered &&
              reviews > 0 &&
              reviewKey !== dismissed && (
                <ReviewBanner
                  duplicates={pairs.length}
                  conflicts={unsent.conflicts.length}
                  fixes={vault.fixes.length}
                  review={() => go("review")}
                  dismiss={() => dismiss(reviewKey)}
                />
              )}
            {unsent.count > unsent.conflicts.length && (
              <p className="unsent" role="status">
                <CloudOff />
                {plural(unsent.count - unsent.conflicts.length, "Change")} Will Be Sent Once the
                Server Can Be Reached
              </p>
            )}
            {view !== "Relationships" && (
              <div className="phone-only phone-count">
                <span className="grow">{plural(results.length, "Contact")}</span>
                {switcher(["List", "Cards"])}
              </div>
            )}
            {content()}
          </div>
        </main>
      )}

      {selected.length > 0 && page === "contacts" && (
        <SelectionBar
          {...{ chosen, ask, each }}
          label={() => setPopup("label")}
          merge={mergeSelected}
          clear={() => select([])}
        />
      )}

      <PhoneTabs
        current={
          page === "review" ? "Review" : directory && (view === "Relationships" ? view : "Contacts")
        }
        reviews={reviews}
        show={show}
        review={() => go("review")}
      />

      {page === "review" && !phone && (
        <Dialog
          title="Review"
          subtitle="Nothing Changes Until You Choose"
          kind="wide"
          close={leavePage}
        >
          {reviewContent}
        </Dialog>
      )}
      {record && popup !== "edit" && (
        <ContactDrawer
          contact={record}
          links={linksOf(record.id)}
          people={people}
          tab={tab}
          error={drawerError}
          changeTab={setTab}
          close={closeDrawer}
          open={open}
          edit={() => setPopup("edit")}
          star={star}
          update={updateOpen}
          archive={() => archive(record)}
          addLabel={() => setPopup("label")}
          addRelationship={() => setPopup("relate")}
          unlink={unlink}
        />
      )}
      {popup === "edit" && record && (
        <ContactEditor
          contact={record}
          overview={vault}
          syncNew={false}
          save={async (changes) => {
            await saveOpen(changes);
            setPopup("");
          }}
          close={() => setPopup("")}
        />
      )}
      {popup === "create" && (
        <ContactEditor
          overview={vault}
          syncNew={preferences.syncNewContacts}
          save={async (changes) => {
            const contact = await vault.create(changes);
            setTab("Overview");
            setCursor(contact.id);
            setRecord(contact);
            setPopup("");
          }}
          close={() => setPopup("")}
        />
      )}
      {popup === "relate" && record && (
        <AddRelationship
          person={firstName(record.data)}
          self={record.id}
          people={vault.records}
          add={async (link: StoredLink) => {
            await saveOpen({ relationships: [...(record.data.relationships ?? []), link] });
            setTab("Relationships");
          }}
          close={() => setPopup("")}
        />
      )}
      {popup === "label" && (
        <AddLabel
          title={record ? `Label ${record.data.name}` : `Label ${plural(chosen.length, "Contact")}`}
          known={vault.facets.tag}
          save={(tags) =>
            record ? saveOpen(addTags(record, tags)) : each((contact) => addTags(contact, tags))
          }
          close={() => setPopup("")}
        />
      )}
      {popup === "filters" &&
        (phone ? (
          <FilterSheet
            {...{ filters, overview: vault, change: applyFilters }}
            close={() => setPopup("")}
          />
        ) : (
          <MoreFilters
            {...{ filters, overview: vault, change: applyFilters }}
            close={() => setPopup("")}
          />
        ))}
      {popup === "transfer" && <Transfer close={() => setPopup("")} refresh={vault.refresh} />}
      {popup === "shortcuts" && <Shortcuts close={() => setPopup("")} />}
      {question && <Confirm question={question} close={() => ask(undefined)} />}
    </div>
  );
}
