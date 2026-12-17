import { MissingPlugin } from "./MissingPlugin";
import { PinOptions } from "./PinOptions";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { command, pick, request } from "./bridge";
import { newId } from "./ids";
import { mergeSettingsEdit } from "./settings";
import {
  allowed,
  filteredActions,
  reconcileDraft,
  editDraft,
  finishSave,
  saveRequests,
  editAppearance,
  hasAppearanceEdits,
  sourceOf,
  projectSavedSlot,
  isContainer,
  STACK,
  LOGIC,
  type Action,
  type ActionFileChoice,
  type Controller,
  type Draft,
  type RecordValue,
  type Slot,
  type Snapshot,
} from "./model";
import { Field, Check, SettingsFields } from "./Fields";
import { FolderExit } from "./FolderExit";
import { Sequence } from "./Sequence";
import { AudioMixer } from "./Mixer";
import { ActionEdit, isEditingTarget } from "./ActionEdit";
import { CommandOutput } from "./CommandOutput";
import { TypingAccess } from "./TypingAccess";
import { AppearanceEditor } from "./Appearance";
import { ChildAppearance, findChild, type ChildAppearanceEdit } from "./ChildAppearance";
import { ImageCropper } from "./ImageCropper";
import { EncoderAppearanceControls } from "./EncoderAppearanceControls";
import { IconLibrary } from "./IconLibrary";
import { IconComposer } from "./IconComposer";
import { ProfileBackups } from "./ProfileBackups";
import { ActionFileChooser } from "./ActionFileChooser";
import type { CropEdit } from "./crop";
import { DeviceCanvas, canvasStyle } from "./DeviceCanvas";
import {
  deviceName,
  geometry,
  hasKeyImages,
  hasEncoderDisplay,
  hasTouchscreen,
  supportedControllers,
  validControl,
  isAssignableSlot,
  outsideControls,
  acceptsInput,
  controlName,
  associatedDevices,
  deviceOptionLabel,
} from "./device";
import { Modal, Plugins, Preferences } from "./Panels";
import {
  ProfileCopyDialog,
  eligibleProfileTargets,
  type ProfileCopyDraft,
} from "./ProfileCopy";
import {
  exportTextDrafts,
  clearDeviceFormDrafts,
  clearTextDrafts,
  importTextDrafts,
  hasTextDrafts,
  exportFormDrafts,
  importFormDrafts,
  getFormDraft,
  setFormDraft,
} from "./transient";
import {
  useNativeFileDrop,
  type DroppedFile,
  type DropControl,
} from "./fileDrop";
import { SmartProfiles, type SmartDraft } from "./SmartProfiles";
import "./style.css";
import "./editor-shell.css";
function EditorIcon({
  name,
}: {
  name: "mixer" | "plugins" | "settings" | "profile" | "search" | "assets" | "sidebar";
}) {
  const paths = {
    sidebar: "M2 3h16v14H2zM7 3v14",
    mixer: "M4 3v14m6-14v14m6-14v14M1 7h6m0 6h6m0-8h6",
    plugins:
      "M7 3V1m6 2V1M4 7H2m2 6H2m14-6h2m-2 6h2M7 17v2m6-2v2M4 3h12v14H4zM7 7h6v6H7z",
    settings: "M3 5h14M3 15h14M7 2v6m6 4v6",
    profile: "M3 4h5l2 2h7v11H3z",
    search: "M14 14l4 4M15 9a6 6 0 1 1-12 0 6 6 0 0 1 12 0",
    assets: "M3 3h6v6H3zm8 0h6v6h-6zM3 11h6v6H3zm8 0h6v6h-6z",
  };
  return (
    <svg
      className="editor-icon"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[name]} />
    </svg>
  );
}
function BrandMark() {
  return (
    <span className="brand-mark" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="currentColor">
        <rect x="3" y="3" width="7" height="7" rx="1.6" />
        <rect x="14" y="3" width="7" height="7" rx="1.6" />
        <rect x="3" y="14" width="7" height="7" rx="1.6" />
        <rect x="14" y="14" width="7" height="7" rx="1.6" />
      </svg>
    </span>
  );
}
export const containsDesktopTyping = (slot: Slot): boolean =>
  (slot.uuid === "com.elgato.streamdeck.system.text" && slot.settings?.isTypingMode === true) ||
  [...(slot.multi_children ?? []).flat(), ...(slot.trigger_children ?? []).filter((s): s is Slot => !!s), ...(slot.stack_children ?? [])].some(containsDesktopTyping);
const iconCache = new Map<string, string | null>();
function ActionIcon({ action }: { action: Action | undefined }) {
  const key = `${action?.uuid}:${action?.icon_generation ?? 0}`;
  const [src, setSrc] = useState<string | null>(iconCache.get(key) ?? null);
  useEffect(() => {
    const controller = new AbortController();
    setSrc(iconCache.get(key) ?? null);
    if (action && !iconCache.has(key))
      request<string | null>("action_icon", {
        uuid: action.uuid,
        generation: action.icon_generation,
      }, controller.signal)
        .then((value) => {
          if (controller.signal.aborted) return;
          if (iconCache.size >= 256 && !iconCache.has(key))
            iconCache.delete(iconCache.keys().next().value!);
          iconCache.set(key, value);
          setSrc(value);
        })
        .catch(() => {});
    return () => {
      controller.abort();
    };
  }, [key]);
  return src ? (
    <img className="action-icon" src={src} alt="" />
  ) : (
    <span className="action-icon fallback" aria-hidden="true">
      {action?.name.slice(0, 1) ?? "+"}
    </span>
  );
}
function pruneCleanDrafts(drafts: Record<string, Draft>) {
  return Object.fromEntries(Object.entries(drafts).filter(([, draft]) =>
    draft.dirty || (draft.appearanceState !== undefined && draft.appearanceState !== draft.baseState),
  ));
}
const defaultSelection = { controller: "Keypad" as Controller, index: 0 };
export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [backgroundBusy, setBackgroundBusy] = useState(false);
  const [cropEdit, setCropEdit] = useState<CropEdit | null>(null);
  const [smartEdit, setSmartEdit] = useState<SmartDraft | null>(null);
  const [smartBusy, setSmartBusy] = useState(false);
  const [actionFileChoice, setActionFileChoice] = useState<ActionFileChoice | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  useEffect(() => {
    const result = snapshot?.file_open;
    if (!result) return;
    setNotice(result.error ? "" : result.message);
    setError(result.error ? result.message : "");
  }, [snapshot?.file_open?.id]);
  const currentDevice = snapshot?.device ?? "";
  const [selections, setSelections] = useState<
    Record<string, { controller: Controller; index: number }>
  >({});
  const selected = selections[currentDevice] ?? defaultSelection;
  function setSelected(value: { controller: Controller; index: number }) {
    const owner = currentDevice;
    setSelections((previous) => ({ ...previous, [owner]: value }));
  }
  const [selectingDevice, setSelectingDevice] = useState(false);
  const [profilesCollapsed, setProfilesCollapsed] = useState(false);
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [childAppearance, setChildAppearance] = useState<ChildAppearanceEdit | null>(null);
  const [search, setSearch] = useState("");
  const [collapsedCategories, setCollapsedCategories] = useState<string[]>([]);
  const [searchCollapse, setSearchCollapse] = useState<{query: string; categories: string[]}>({query: "", categories: []});
  function changeSearch(value: string) {
    const query = value.trim().toLocaleLowerCase();
    setSearch(value);
    setSearchCollapse(previous => previous.query === query ? previous : {query, categories: []});
  }
  const [filter, setFilter] = useState<Controller | "All">("All");
  const [panel, setPanel] = useState<
    "plugins" | "preferences" | "logs" | "mixer" | "icons" | "composer" | "backups" | null
  >(null);
  const [libraryEdit, setLibraryEdit] = useState<{
    kind: "profile" | "page";
    device?: string;
    id?: string;
    name: string;
    operation: "create" | "rename" | "delete" | "duplicate";
  } | null>(null);
  const [copyProfile, setCopyProfile] = useState<ProfileCopyDraft | null>(null);
  const profileCopySerial = useRef(0);
  const [copyingProfile, setCopyingProfile] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editBusy, setEditBusy] = useState(false);
  const [editMenuRequest, setEditMenuRequest] = useState<{
    id: number;
    anchor?: { x: number; y: number };
  }>({ id: 0 });
  const form = useRef<HTMLFormElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const [booted, setBooted] = useState(false);
  const [bootAttempt, setBootAttempt] = useState(0);
  const [dismissedBackupReview, setDismissedBackupReview] = useState<string>();
  const [resetKey, setResetKey] = useState(0);
  const latestSnapshot = useRef<Snapshot | null>(null);
  const snapshotPush = useRef(0);
  const persistTimer = useRef<number | undefined>(undefined);
  const [textRevision, setTextRevision] = useState(0);
  const onError = useCallback((e: unknown) => {
    setError(e instanceof Error ? e.message : String(e));
  }, []);
  const accept = useCallback((next: Snapshot) => {
    latestSnapshot.current = next;
    setSnapshot(next);
    const activeProfile = next.library.active_profile;
    const activePage = next.library.active_page;
    const profiles = new Map(next.library.profiles.map((profile) => [profile.id, profile]));
    const visible = new Map(next.slots.map((slot) => [slot.context, slot]));
    setDrafts((prev) => {
      let changed = false;
      const result = { ...prev };
      for (const [context, existing] of Object.entries(prev)) {
        const slot = visible.get(context);
        const owner = existing.owner;
        const profile = owner ? profiles.get(owner.profile) : undefined;
        if (!slot && owner?.device === next.device &&
          ((profile?.pin_page !== owner.page && !profile?.pages.some((page) => page.id === owner.page)) ||
            (owner.profile === activeProfile && owner.page === activePage))) {
          delete result[context];
          changed = true;
        } else if (slot) {
          const draft = reconcileDraft(existing, slot);
          if (draft !== existing || !owner) {
            result[context] = {
              ...draft,
              owner: owner ?? {
                device: next.device,
                profile: activeProfile,
                page: (slot.pinned && profiles.get(activeProfile)?.pin_page) || activePage,
              },
            };
            changed = true;
          }
        }
      }
      return changed ? result : prev;
    });
  }, []);
  const refreshSnapshot = useCallback(async () => {
    const before = snapshotPush.current;
    const next = await request<Snapshot>("snapshot");
    if (snapshotPush.current !== before && latestSnapshot.current)
      return latestSnapshot.current;
    accept(next);
    return next;
  }, [accept]);
  useEffect(() => {
    let live = true;
    let latest: Snapshot | null = null;
    let ready = false;
    const stop = window.deckforge?.onSnapshot((s) => {
      snapshotPush.current++;
      latest = s;
      if (live && ready) accept(s);
    });
    Promise.all([
      request<Snapshot>("snapshot"),
      request<RecordValue | null>("ui_state_get"),
    ])
      .then(([s, state]) => {
        if (!live) return;
        if (state) {
          if (state.drafts) setDrafts(pruneCleanDrafts(state.drafts));
          if (state.selections) setSelections(state.selections);
          else if (state.selected)
            setSelections({ [s.device]: state.selected });
          if (typeof state.search === "string") setSearch(state.search);
          if (typeof state.profilesCollapsed === "boolean") setProfilesCollapsed(state.profilesCollapsed);
          if (Array.isArray(state.collapsedCategories))
            setCollapsedCategories(state.collapsedCategories.filter((value: unknown): value is string => typeof value === "string"));
          if (["All", "Keypad", "Encoder", "Neo"].includes(state.filter))
            setFilter(state.filter);
          importTextDrafts(state.textDrafts);
          importFormDrafts(state.formDrafts);
          if (["plugins", "preferences", "logs", "mixer", "icons", "composer", "backups"].includes(state.panel))
            setPanel(state.panel);
          if (state.copyProfile) setCopyProfile(state.copyProfile);
          if (state.cropEdit) setCropEdit(state.cropEdit);
          if (state.childAppearance) setChildAppearance(state.childAppearance);
          if (state.smartEdit) setSmartEdit(state.smartEdit);
          if (state.actionFileChoice) setActionFileChoice(state.actionFileChoice);
          if (state.libraryEdit)
            setLibraryEdit({
              ...state.libraryEdit,
              device: state.libraryEdit.device ?? s.device,
            });
        }
        ready = true;
        accept(latest ?? s);
        setBooted(true);
        requestAnimationFrame(() => {
          if (live) window.dispatchEvent(new CustomEvent("deckforge-ready"));
        });
      })
      .catch((error) => { if (live) onError(error); });
    return () => {
      live = false;
      stop?.();
    };
  }, [accept, bootAttempt, onError]);
  useEffect(() => {
    const changed = () => setTextRevision((v) => v + 1);
    window.addEventListener("deckforge-draft-change", changed);
    return () => window.removeEventListener("deckforge-draft-change", changed);
  }, []);
  const stateForPersistence = () => ({
    drafts: pruneCleanDrafts(drafts),
    selected,
    selections,
    profilesCollapsed,
    search,
    collapsedCategories,
    filter,
    textDrafts: exportTextDrafts(),
    formDrafts: exportFormDrafts(),
    panel,
    libraryEdit,
    copyProfile,
    cropEdit,
    childAppearance,
    smartEdit,
    actionFileChoice,
  });
  useEffect(() => {
    if (!booted) return;
    persistTimer.current = window.setTimeout(() => {
      persistTimer.current = undefined;
      void request("ui_state_set", { state: stateForPersistence() }).catch(onError);
    }, 150);
    return () => window.clearTimeout(persistTimer.current);
  }, [
    drafts,
    selected,
    selections,
    profilesCollapsed,
    search,
    collapsedCategories,
    filter,
    booted,
    textRevision,
    panel,
    libraryEdit,
    copyProfile,
    cropEdit,
    childAppearance,
    smartEdit,
    actionFileChoice,
    onError,
  ]);
  useEffect(() => {
    const pending = snapshot?.pending_action_file;
    setActionFileChoice((current) => pending ? current?.id === pending.id ? current : { id: pending.id, root: pending.info.roots[0]?.index ?? 0, query: "" } : null);
  }, [snapshot?.pending_action_file?.id]);
  async function finishActionFile(cancel = false) {
    const pending = snapshot?.pending_action_file;
    if (!pending || editBusy || saving) return;
    if (!cancel && pending.destination && !savedOnly(pending.destination.expected_target ?? undefined, "replacing this action")) return;
    setEditBusy(true); setError("");
    try {
      const message = await request<string | null>(cancel ? "action_file_cancel" : "action_file_choose", {
        id: pending.id, ...(cancel ? {} : { root: actionFileChoice?.id === pending.id ? actionFileChoice.root : 0 }),
      });
      await refreshSnapshot();
      setNotice(message || "Action import cancelled.");
    } catch (error) { onError(error); } finally { setEditBusy(false); }
  }
  async function prepareActionFile(path: string, device: string, destination: RecordValue) {
    const message = await request<string>("action_file_prepare", { path, device, destination });
    await refreshSnapshot(); setError(""); setNotice(message);
  }
  async function hide() {
    try {
      window.clearTimeout(persistTimer.current);
      await request("ui_state_set", { state: stateForPersistence() });
      await request("window", { action: "hide" });
    } catch (e) {
      onError(e);
    }
  }
  const runSnapshot = useCallback(
    async (payload: RecordValue, capturedDevice = currentDevice) => {
      try {
        setError("");
        await command(payload, capturedDevice);
        if (payload.command === "device_forget") {
          const device = payload.device ?? capturedDevice;
          clearDeviceFormDrafts(device);
          setDrafts((previous) => Object.fromEntries(
            Object.entries(previous).filter(([, draft]) => draft.owner?.device !== device),
          ));
          setSelections((previous) => {
            const next = { ...previous };
            delete next[device];
            return next;
          });
        }
        const fresh = await refreshSnapshot();
        if (payload.command === "device_forget")
          document
            .querySelector<HTMLButtonElement>(
              '[aria-label="Close Preferences"]',
            )
            ?.focus();
        return fresh;
      } catch (e) {
        onError(e);
        return null;
      }
    },
    [refreshSnapshot, onError, currentDevice],
  );
  const run = useCallback(async (payload: RecordValue, device?: string) =>
    !!await runSnapshot(payload, device), [runSnapshot]);
  async function runEdit(payload: RecordValue, device = currentDevice) {
    if (editBusy || saving) return false;
    setEditBusy(true);
    try {
      return await run(payload, device);
    } finally {
      setEditBusy(false);
    }
  }
  async function selectDevice(device: string) {
    if (device === currentDevice || selectingDevice) return;
    setSelectingDevice(true);
    try {
      await run({ command: "device_select", device });
    } finally {
      setSelectingDevice(false);
    }
  }
  const slot = snapshot?.slots.find(
    (s): s is Slot & { controller: Controller } =>
      isAssignableSlot(s) &&
      s.controller === selected.controller &&
      s.index === selected.index,
  );
  const selectedAvailable =
    !!snapshot && validControl(snapshot, selected.controller, selected.index);
  useEffect(() => {
    if (!snapshot) return;
    if (
      !validControl(snapshot, selected.controller, selected.index) &&
      !snapshot.slots.some(
        (s) =>
          s.controller === selected.controller && s.index === selected.index,
      )
    )
      setSelected({ controller: "Keypad", index: 0 });
    if (filter !== "All" && !supportedControllers(snapshot).includes(filter))
      setFilter("All");
  }, [
    snapshot?.device,
    snapshot?.device_model,
    snapshot?.library.active_profile,
    snapshot?.library.active_page,
    !!slot,
    snapshot?.device_geometry?.keys,
    snapshot?.device_geometry?.dials,
    selected.controller,
    selected.index,
    filter,
  ]);
  const draftFor = (target: Slot) => ({
    ...reconcileDraft(undefined, target),
    owner: snapshot ? {
      device: currentDevice,
      profile: snapshot.library.active_profile,
      page: (target.pinned && snapshot.library.profiles.find((p) => p.id === snapshot.library.active_profile)?.pin_page) || snapshot.library.active_page,
    } : undefined,
  });
  const draft = slot
    ? (drafts[slot.context] ?? draftFor(slot))
    : undefined;
  const action = snapshot?.actions.find((a) => a.uuid === slot?.uuid);
  const profile = snapshot?.library.profiles.find(
    (p) => p.id === snapshot.library.active_profile,
  );
  const page = profile?.pages.find(
    (p) => p.id === snapshot?.library.active_page,
  );
  const folderPages: [string, string][] = (profile?.pages ?? [])
    .filter((candidate) => candidate.id !== profile?.pin_page)
    .map((candidate) => [candidate.id, candidate.name]);
  const readonly = profile?.readonly ?? false;
  async function chooseBackground() {
    if (!page || !profile || readonly || backgroundBusy) return;
    const owner = { device: currentDevice, profile: profile.id, id: page.id };
    setBackgroundBusy(true);
    try {
      const path = await pick("image");
      if (path)
        await run(
          {
            command: "page_background",
            profile: owner.profile,
            id: owner.id,
            path,
          },
          owner.device,
        );
    } catch (error) {
      onError(error);
    } finally {
      setBackgroundBusy(false);
    }
  }

  function openProfileCopy() {
    if (!snapshot || !profile) return;
    const devices = associatedDevices(snapshot).map((device) => ({
      ...device,
    }));
    setError("");
    setCopyProfile({
      operation_id: String(++profileCopySerial.current),
      device: currentDevice,
      profile: profile.id,
      source_name: profile.name,
      devices,
      target_device:
        eligibleProfileTargets(devices, currentDevice)[0]?.id ?? "",
      name: `${profile.name} copy`,
      simulate: snapshot.simulate,
    });
  }
  async function submitProfileCopy() {
    if (
      !copyProfile ||
      copyingProfile ||
      !eligibleProfileTargets(copyProfile.devices, copyProfile.device).some(
        (device) => device.id === copyProfile.target_device,
      )
    )
      return;
    const captured = copyProfile;
    setCopyingProfile(true);
    try {
      if (
        await run(
          {
            command: "profile_copy_to_device",
            device: captured.device,
            profile: captured.profile,
            target_device: captured.target_device,
            ...(captured.name.trim() ? { name: captured.name.trim() } : {}),
          },
          captured.device,
        )
      ) {
        setCopyProfile((current) =>
          current?.operation_id === captured.operation_id ? null : current,
        );
        const target = captured.devices.find(
          (device) => device.id === captured.target_device,
        );
        setNotice(
          `Copied ${captured.source_name} to ${target?.name ?? captured.target_device}`,
        );
      }
    } finally {
      setCopyingProfile(false);
    }
  }
  function change(patch: Partial<Draft>) {
    if (!slot || !draft) return;
    const rendered = draft;
    const live = latestSnapshot.current?.slots.find((candidate) => candidate.context === slot.context);
    setDrafts((prev) => {
      const latest = reconcileDraft(prev[slot.context] ?? rendered, live ?? slot);
      const edit = Object.hasOwn(patch, "settings")
        ? {
            ...patch,
            settings: mergeSettingsEdit(
              rendered.settings,
              patch.settings,
              latest.settings,
            ),
          }
        : Object.hasOwn(patch, "raw")
          ? {
              ...patch,
              raw: mergeSettingsEdit(rendered.raw, patch.raw, latest.raw),
            }
          : patch;
      return { ...prev, [slot.context]: editDraft(latest, edit) };
    });
  }
  const appearanceStale =
    !!slot &&
    !!draft &&
    hasAppearanceEdits(draft) &&
    draft.appearanceExpectedState !== undefined &&
    draft.appearanceExpectedState !== slot.state;
  async function save() {
    if (
      !slot ||
      !draft ||
      !draft.dirty ||
      readonly ||
      saving ||
      editBusy ||
      !form.current?.reportValidity()
    )
      return;
    if (appearanceStale) {
      onError(
        new Error(
          "The action state changed. Refresh the appearance state and preview before saving.",
        ),
      );
      return;
    }
    if (hasTextDrafts(slot.context)) {
      onError(
        new Error(
          "Apply or discard the pending advanced settings text before saving.",
        ),
      );
      return;
    }
    const target = slot;
    const savingDraft = draft;
    const historyGroup = newId();
    setSaving(true);
    try {
      const requests = saveRequests(target, savingDraft, action?.user_title_enabled !== false);
      if (!requests.length) {
        setDrafts((prev) => ({
          ...prev,
          [target.context]: finishSave(prev[target.context], savingDraft, target),
        }));
      }
      let savedSlot = target;
      setError("");
      for (const [index, payload] of requests.entries()) {
        await command({ ...payload, history_group: historyGroup }, currentDevice);
        const fresh = await refreshSnapshot().catch((error) => {
          onError(error);
          return null;
        });
        // Native snapshots show only the selected page and device.
        savedSlot = fresh?.slots.find((candidate) => candidate.context === target.context)
          ?? projectSavedSlot(savedSlot, payload);
        const authoritative = savedSlot;
        setDrafts((prev) => ({
          ...prev,
          [target.context]: finishSave(
            prev[target.context], savingDraft, authoritative,
            index === requests.length - 1 && prev[target.context]?.revision === savingDraft.revision ? undefined : payload,
          ),
        }));
      }
      setNotice("Action saved");
    } catch (error) {
      onError(error);
    } finally {
      setSaving(false);
    }
  }
  const historyContexts = snapshot?.history?.contexts;
  const historyDirty = Object.entries(drafts).some(([context, value]) =>
    value.dirty && (!historyContexts || historyContexts.includes(context)))
    || Object.keys(exportTextDrafts()).some((key) => !historyContexts || historyContexts.some(
      (context) => key.startsWith(context + ":") || key.startsWith(context + "/")));
  async function reverseEdit(redo: boolean) {
    if (!snapshot?.history || saving || editBusy || selectingDevice || document.querySelector("dialog[open]")) return;
    if (historyDirty) {
      onError(new Error("Save or revert pending editor changes before using undo or redo."));
      return;
    }
    const label = redo ? snapshot.history.redo : snapshot.history.undo;
    if (!label) return;
    setEditBusy(true);
    try {
      if (await run({ command: redo ? "history_redo" : "history_undo", expected_revision: snapshot.history.revision }, currentDevice))
        setNotice(`${redo ? "Redid" : "Undid"}: ${label}`);
    } finally { setEditBusy(false); }
  }
  // Keyboard routing must match the controls just committed to the DOM. A
  // passive effect could briefly keep the previous busy/clipboard state after
  // Cut becomes ready, causing an immediate Escape to be ignored.
  useLayoutEffect(() => {
    function key(event: KeyboardEvent) {
      if (document.querySelector("dialog[open]")) return;
      if (!event.defaultPrevented && !event.repeat && !event.altKey && !isEditingTarget(event.target)
        && (event.ctrlKey || event.metaKey)
        && (event.key.toLowerCase() === "z" || (!event.shiftKey && event.key.toLowerCase() === "y"))) {
        event.preventDefault();
        void reverseEdit(event.shiftKey || event.key.toLowerCase() === "y");
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        searchRef.current?.focus();
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        void save();
      }
      if (
        event.defaultPrevented ||
        event.repeat ||
        event.altKey ||
        event.shiftKey ||
        isEditingTarget(event.target)
      )
        return;
      if (
        event.key === "Escape" &&
        snapshot?.clipboard?.mode === "cut" &&
        !document.querySelector(
          ".control-edit-menu[open],.page-menu[open],.sidebar-bottom details[open]",
        )
      ) {
        event.preventDefault();
        void cancelCut();
        return;
      }
      const shortcut = event.key.toLowerCase();
      if (
        (event.ctrlKey || event.metaKey) &&
        ["c", "x", "v"].includes(shortcut)
      ) {
        event.preventDefault();
        if (shortcut === "v") void pasteAction();
        else void clipboardAction(shortcut === "x" ? "cut" : "copy");
      } else if (event.key === "Delete" && !event.ctrlKey && !event.metaKey) {
        event.preventDefault();
        void removeAction();
      }
    }
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [
    snapshot,
    slot,
    draft,
    drafts,
    saving,
    editBusy,
    selectingDevice,
    historyDirty,
    selected,
    readonly,
    textRevision,
  ]);
  function openControlMenu(
    target: typeof selected,
    anchor?: { x: number; y: number },
  ) {
    if (document.querySelector("dialog[open]")) return false;
    setSelected(target);
    setEditMenuRequest((previous) => ({ id: previous.id + 1, anchor }));
    return true;
  }
  function hasUnsaved(context: string | undefined) {
    return !!context && (!!drafts[context]?.dirty || hasTextDrafts(context));
  }
  function savedOnly(context: string | undefined, operation: string) {
    if (hasUnsaved(context)) {
      onError(new Error(`Save or revert changes before ${operation}.`));
      return false;
    }
    return true;
  }
  async function cancelCut() {
    if (editBusy || saving) return;
    if (await run({ command: "slot_clipboard_clear" }))
      setNotice("Cut cancelled; the source action is unchanged.");
  }
  async function containerClipboard(payload: RecordValue) {
    if (readonly && payload.command !== "slot_copy") return false;
    if (
      !slot ||
      editBusy ||
      saving ||
      !savedOnly(slot.context, "copying or pasting nested actions")
    )
      return false;
    if (
      payload.command === "child_paste" &&
      snapshot?.clipboard?.mode === "cut" &&
      !savedOnly(
        snapshot.clipboard.root_context ?? snapshot.clipboard.context,
        "moving the cut action",
      )
    )
      return false;
    if (payload.command === "child_transfer") {
      const source = snapshot?.slots.find(s => s.context === payload.source_context);
      if (!source) { onError(new Error("Drag source is no longer on this page.")); return false; }
      if (!savedOnly(source.context, payload.copy ? "copying this action" : "moving this action")) return false;
    }
    setEditBusy(true);
    try {
      const applied = await run(payload);
      if (applied)
        setNotice(
          payload.command === "child_transfer"
            ? (payload.copy ? "Copied action into container" : "Moved action into container")
            : payload.command === "child_paste"
            ? "Pasted action"
            : payload.command === "slot_cut"
              ? "Action cut. Select a destination and paste."
              : "Action copied. Select a destination and paste.",
        );
      return applied;
    } finally {
      setEditBusy(false);
    }
  }
  async function clipboardAction(mode: "copy" | "cut") {
    if (!slot || editBusy || saving || (mode === "cut" && readonly)) return;
    if (
      !savedOnly(
        slot.context,
        `${mode === "copy" ? "copying" : "cutting"} this action`,
      )
    )
      return;
    setEditBusy(true);
    try {
      if (
        await run({
          command: mode === "copy" ? "slot_copy" : "slot_cut",
          context: slot.context,
        })
      )
        setNotice(
          `${mode === "copy" ? "Copied" : "Cut"} ${slot.name}. Select a destination and paste.`,
        );
    } finally {
      setEditBusy(false);
    }
  }
  const incomingBackupReview = snapshot?.pending_backup_review;
  const backupReview = dismissedBackupReview && incomingBackupReview?.review_id === dismissedBackupReview
    ? null : incomingBackupReview;
  useEffect(() => {
    if (backupReview) setPanel("backups");
  }, [backupReview?.review_id]);
  const dropHandler = useRef(dropFile);
  useLayoutEffect(() => { dropHandler.current = dropFile; });
  const handleDrop = useCallback((file: DroppedFile, target: DropControl | null) =>
    dropHandler.current(file, target), []);
  const nativeDropTarget = useNativeFileDrop(handleDrop, onError);
  async function dropFile(file: DroppedFile, target: DropControl | null) {
    if (!snapshot || editBusy || saving)
      throw new Error(
        "Wait for the current edit to finish before dropping a file.",
      );
    if (document.querySelector("dialog[open]"))
      throw new Error("Close the dialog before dropping a file.");
    const device = currentDevice;
    if (file.kind === "action" && target) {
      if (readonly)
        throw new Error("Cannot drop an action into a read-only profile.");
      if (!validControl(snapshot, target.controller, target.index))
        throw new Error("Choose a control within this device layout.");
      const destination = snapshot.slots.find(
        (s) => s.controller === target.controller && s.index === target.index,
      );
      if (!savedOnly(destination?.context, "replacing this action")) return;
      setSelected(target);
      setEditBusy(true);
      try {
        await prepareActionFile(file.path, device, {
          controller: target.controller, index: target.index,
          expected_target: destination?.context ?? null,
          expected_profile: snapshot.library.active_profile,
          expected_page: snapshot.library.active_page,
        });
      } finally {
        setEditBusy(false);
      }
    } else {
      setEditBusy(true);
      try {
        const message = await request<string>("open_file", {
          path: file.path,
          device,
        });
        await refreshSnapshot();
        setError("");
        setNotice(message);
      } finally {
        setEditBusy(false);
      }
    }
  }
  async function shareAction(mode: "import" | "export") {
    if (!snapshot || editBusy || saving || (mode === "import" && readonly))
      return;
    if (!validControl(snapshot, selected.controller, selected.index)) return;
    if (mode === "export" && !slot) return;
    if (
      !savedOnly(
        slot?.context,
        mode === "import" ? "replacing this action" : "exporting this action",
      )
    )
      return;
    const device = currentDevice;
    const payload =
      mode === "export"
        ? { command: "slot_export", context: slot!.context }
        : {
            command: "slot_import",
            controller: selected.controller,
            index: selected.index,
            expected_target: slot?.context ?? null,
            expected_profile: snapshot.library.active_profile,
            expected_page: snapshot.library.active_page,
          };
    setEditBusy(true);
    try {
      const path = await pick(mode === "export" ? "export_action" : "action");
      if (path) {
        if (mode === "import") {
          const { command: _command, ...destination } = payload;
          await prepareActionFile(path, device, destination);
        } else if (await run({ ...payload, path }, device)) setNotice("Action exported");
      }
    } catch (error) {
      onError(error);
    } finally {
      setEditBusy(false);
    }
  }
  async function pasteAction(target = selected) {
    const clipboard = snapshot?.clipboard;
    if (!clipboard || readonly || editBusy || saving) return;
    if (!snapshot || !validControl(snapshot, target.controller, target.index)) {
      onError(
        new Error("Select a control within this device layout before pasting."),
      );
      return;
    }
    const destination = snapshot?.slots.find(
      (s) => s.controller === target.controller && s.index === target.index,
    );
    if (
      !savedOnly(destination?.context, "replacing this action") ||
      (clipboard.mode === "cut" &&
        !savedOnly(
          clipboard.root_context ?? clipboard.context,
          "moving the cut action",
        ))
    )
      return;
    const metadata = snapshot?.actions.find((a) => a.uuid === clipboard.uuid);
    if (metadata && !metadata.controllers.includes(target.controller)) {
      onError(new Error("The copied action does not support that control."));
      return;
    }
    setEditBusy(true);
    try {
      if (
        await run({
          command: "slot_paste",
          controller: target.controller,
          index: target.index,
          expected_target: destination?.context ?? null,
        })
      ) {
        setNotice(`Pasted ${clipboard.name}`);
      }
    } finally {
      setEditBusy(false);
    }
  }
  async function transferAction(
    context: string,
    target: typeof selected,
    copy: boolean,
  ) {
    if (readonly || editBusy || saving) return;
    const source = snapshot?.slots.find(
      (s): s is Slot & { controller: Controller } =>
        isAssignableSlot(s) && s.context === context,
    );
    const destination = snapshot?.slots.find(
      (s) => s.controller === target.controller && s.index === target.index,
    );
    if (destination?.context === context) return;
    if (
      !savedOnly(
        context,
        copy ? "copying this action" : "moving this action",
      ) ||
      !savedOnly(destination?.context, "replacing this action")
    )
      return;
    const metadata = snapshot?.actions.find((a) => a.uuid === source?.uuid);
    if (metadata && !metadata.controllers.includes(target.controller)) {
      onError(new Error("This action does not support that control."));
      return;
    }
    const reverse = snapshot?.actions.find((a) => a.uuid === destination?.uuid);
    if (
      !copy &&
      source &&
      reverse &&
      !reverse.controllers.includes(source.controller)
    ) {
      onError(
        new Error(
          "These actions cannot swap because their supported controls differ.",
        ),
      );
      return;
    }
    setEditBusy(true);
    try {
      if (
        await run({
          command: "slot_transfer",
          context,
          controller: target.controller,
          index: target.index,
          copy,
          expected_target: destination?.context ?? null,
        })
      ) {
        setSelected(target);
        setNotice(`${copy ? "Copied" : "Moved"} ${source?.name ?? "action"}`);
      }
    } finally {
      setEditBusy(false);
    }
  }
  async function removeAction() {
    if (
      !slot ||
      readonly ||
      saving ||
      editBusy ||
      !savedOnly(slot.context, "removing this action")
    )
      return;
    setEditBusy(true);
    try {
      if (await run({ command: "remove", context: slot.context }))
        setNotice("Action removed");
    } finally {
      setEditBusy(false);
    }
  }
  async function assign(uuid: string, target = selected) {
    if (readonly || editBusy || saving) return;
    if (!snapshot || !validControl(snapshot, target.controller, target.index)) {
      onError(new Error("Select a control within this device layout first."));
      return;
    }
    const destination = snapshot?.slots.find(
      (s) => s.controller === target.controller && s.index === target.index,
    );
    if (!savedOnly(destination?.context, "replacing this action")) return;

    const metadata = snapshot?.actions.find((a) => a.uuid === uuid);
    if (metadata?.enabled === false) {
      onError(
        new Error(
          "Enable this plugin in Plugins before assigning its actions.",
        ),
      );
      return;
    }
    if (!metadata || !allowed(metadata, target.controller)) {
      onError(new Error("This action does not support that control."));
      return;
    }
    if (
      await runEdit({
        command: "assign",
        controller: target.controller,
        index: target.index,
        uuid,
      })
    ) {
      setSelected(target);
      setNotice(`${metadata.name} assigned`);
    }
  }
  async function testPress() {
    if (
      !slot ||
      slot.plugin_disabled ||
      !snapshot ||
      !acceptsInput(snapshot, slot.controller, slot.index) || containsDesktopTyping(slot)
    )
      return;
    const prefix = slot.controller === "Encoder" ? "dial" : "key";
    if (
      await run({ command: "input", event: `${prefix}Down`, index: slot.index })
    )
      await run({ command: "input", event: `${prefix}Up`, index: slot.index });
  }
  async function chooseImport() {
    try {
      const path = await pick("profile");
      if (path && (await run({ command: "import_profile", path })))
        setNotice("Profile imported");
    } catch (e) {
      onError(e);
    }
  }
  function drop(
    event: React.DragEvent,
    target: { controller: Controller; index: number },
  ) {
    event.preventDefault();
    const context = event.dataTransfer.getData("application/x-deckforge-slot");
    if (context) {
      void transferAction(
        context,
        target,
        Boolean(event.ctrlKey || event.metaKey),
      );
      return;
    }
    const uuid = event.dataTransfer.getData("application/x-deckforge-action");
    if (uuid) void assign(uuid, target);
  }
  if (!snapshot)
    return (
      <main className="loading">
        <BrandMark />
        <h1>Deckforge</h1>
        <p role={error ? "alert" : "status"}>
          {error || "Connecting to your device and plugins…"}
        </p>
        {error && (
          <button
            onClick={() => { setError(""); setBootAttempt((attempt) => attempt + 1); }}
          >
            Retry connection
          </button>
        )}
      </main>
    );
  const availableControllers = supportedControllers(snapshot);
  const visible = filteredActions(
    snapshot.actions,
    search,
    filter,
    availableControllers,
  );
  const overflow = outsideControls(snapshot);
  const archivedOverflow = snapshot.overflow_slots ?? [];
  const categories = [...new Set(visible.map((a) => a.category))];
  const categoryQuery = search.trim().toLocaleLowerCase();
  const closedCategories = categoryQuery
    ? searchCollapse.query === categoryQuery ? searchCollapse.categories : []
    : collapsedCategories;
  const allCategoriesClosed = categories.length > 0 && categories.every(category => closedCategories.includes(category));
  function toggleCategory(category: string) {
    const toggle = (values: string[]) => values.includes(category)
      ? values.filter(value => value !== category) : [...values, category];
    if (categoryQuery) setSearchCollapse(previous => ({query: categoryQuery, categories: toggle(previous.query === categoryQuery ? previous.categories : [])}));
    else setCollapsedCategories(toggle);
  }
  const slotButton = (controller: Controller, index: number) => {
    const target = { controller, index };
    const item = snapshot.slots.find(
      (s) => s.controller === controller && s.index === index,
    );
    const controlPreview =
      item?.preview ||
      (controller === "Encoder"
        ? snapshot.encoder_background_tiles?.[index]
        : undefined);
    const active =
      selected.controller === controller && selected.index === index;
    return (
      <button
        key={index}
        data-drop-controller={controller}
        data-drop-index={index}
        type="button"
        className={
          (controller === "Neo"
            ? "deck-infobar"
            : controller === "Keypad"
              ? "deck-key"
              : "deck-dial") +
          (active ? " selected" : "") +
          (!item ? " unassigned" : "") +
          (!readonly &&
          !saving &&
          !editBusy &&
          nativeDropTarget?.controller === controller &&
          nativeDropTarget.index === index
            ? " file-drop-target"
            : "") +
          (item &&
          snapshot.clipboard?.mode === "cut" &&
          snapshot.clipboard.context === item.context
            ? " cut-control"
            : "")
        }
        aria-label={`${controlName(controller, snapshot)}${controller === "Neo" ? "" : ` ${index + 1}`}: ${item?.name ?? "Unassigned"}`}
        title={`${controlName(controller, snapshot)}${controller === "Neo" ? "" : ` ${index + 1}`}: ${item?.name ?? "Unassigned"}${item?.title ? `\n${item.title}` : ""}`}
        aria-pressed={active}
        onClick={() => setSelected(target)}
        onContextMenu={(event) => {
          if (openControlMenu(target, { x: event.clientX, y: event.clientY }))
            event.preventDefault();
        }}
        onKeyDown={(event) => {
          if (
            event.key === "ContextMenu" ||
            (event.shiftKey && event.key === "F10")
          ) {
            const rect = event.currentTarget.getBoundingClientRect();
            if (openControlMenu(target, { x: rect.left, y: rect.bottom })) {
              event.preventDefault();
              event.stopPropagation();
            }
          }
        }}
        draggable={!!item && !editBusy && !saving}
        onDragStart={(event) => {
          if (!item) return;
          if (
            (readonly && !event.ctrlKey && !event.metaKey) ||
            !savedOnly(item.context, "moving or copying this action")
          ) {
            event.preventDefault();
            return;
          }
          event.dataTransfer.setData(
            "application/x-deckforge-slot",
            item.context,
          );
          // WebKitGTK needs a standard format for native drag feedback. The
          // custom type remains the only payload accepted by our drop handler.
          event.dataTransfer.setData("text/plain", item.name || item.uuid);
          event.dataTransfer.effectAllowed = "copyMove";
          // Keep the open container inspector available as a drop destination.
        }}
        onDragOver={(e) => {
          if (
            e.dataTransfer.types.includes("application/x-deckforge-action") ||
            e.dataTransfer.types.includes("application/x-deckforge-slot")
          ) {
            e.preventDefault();
            e.dataTransfer.dropEffect =
              !e.dataTransfer.types.includes("application/x-deckforge-slot") ||
              e.ctrlKey ||
              e.metaKey
                ? "copy"
                : "move";
          }
        }}
        onDrop={(e) => drop(e, target)}
      >
        {controller === "Encoder" && !hasEncoderDisplay(snapshot) ? (
          <span className="dial-assignment">
            <span>Dial {index + 1}</span>
            <strong>{item?.name ?? "Unassigned"}</strong>
          </span>
        ) : !hasKeyImages(snapshot) && controller === "Keypad" ? (
          <span className="pedal-assignment">
            <span>Pedal {index + 1}</span>
            <strong>{item?.name ?? "Unassigned"}</strong>
          </span>
        ) : controlPreview ? (
          <img
            src={
              controlPreview.startsWith("data:")
                ? controlPreview
                : `data:image/png;base64,${controlPreview}`
            }
            alt=""
          />
        ) : (
          <span className="empty-control">+</span>
        )}
        {!item && controlPreview && (
          <span className="empty-control background-add">+</span>
        )}
        {item &&
          snapshot.clipboard?.mode === "cut" &&
          snapshot.clipboard.context === item.context && (
            <span className="cut-badge">Cut</span>
          )}
        {item?.pinned && (
          <span className="pin" title="Pinned">
            ◆
          </span>
        )}
        <span className="sr-only">{item?.title}</span>
        {controller === "Encoder" && snapshot.device_model !== "galleon" && (
          <span className="dial-knob" aria-hidden="true">
            {item?.software_icon?.trim() ? (
              <img
                className="dial-software-icon"
                src={
                  item.software_icon.startsWith("data:image/png;base64,")
                    ? item.software_icon
                    : `data:image/png;base64,${item.software_icon}`
                }
                alt=""
                draggable={false}
              />
            ) : (
              <i />
            )}
          </span>
        )}
      </button>
    );
  };
  return (
    <div className="application">
      <header className="app-header">
        <button type="button" className="profiles-toggle"
          aria-label={profilesCollapsed ? "Show profiles and tools" : "Hide profiles and tools"}
          title={profilesCollapsed ? "Show profiles and tools" : "Hide profiles and tools"}
          aria-expanded={!profilesCollapsed} aria-controls="profile-library"
          onClick={() => setProfilesCollapsed(value => !value)}>
          <EditorIcon name="sidebar" />
        </button>
        <div className="brand">
          <BrandMark />
          <strong>Deckforge</strong>
          <span className="platform-label">LINUX</span>
        </div>
        <div
          className="device-status"
          title={snapshot.connection_error || snapshot.device}
        >
          <span className={"dot " + (snapshot.connected ? "online" : "")} />
          <label className="device-picker">
            <span className="sr-only">Selected device</span>
            <select
              value={snapshot.device}
              disabled={selectingDevice}
              onChange={(event) => void selectDevice(event.target.value)}
              title={`${deviceName(snapshot)} · ${snapshot.device}`}
            >
              {associatedDevices(snapshot).map((device) => (
                <option
                  key={device.id}
                  value={device.id}
                  title={`${device.name} · ${device.id}`}
                >
                  {deviceOptionLabel(
                    device,
                    associatedDevices(snapshot),
                    snapshot.simulate,
                  )}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="header-tools">
          <button aria-label="Audio mixer" title="Audio mixer" onClick={() => setPanel("mixer")}>
            <EditorIcon name="mixer" />
            <span className="header-label">Audio mixer</span>
          </button>
          <button aria-label={`Plugins ${snapshot.plugins.length}`} title="Plugins" onClick={() => setPanel("plugins")}>
            <EditorIcon name="plugins" />
            <span className="header-label">Plugins</span>
            <span className="count">{snapshot.plugins.length}</span>
          </button>
          <button aria-label="Preferences" title="Preferences" onClick={() => setPanel("preferences")}>
            <EditorIcon name="settings" />
            <span className="header-label">Preferences</span>
          </button>
          {(snapshot?.typing_status?.phase === "typing" ||
            snapshot?.typing_status?.phase === "stopping") && (
            <button
              type="button"
              aria-label="Stop desktop typing"
              disabled={snapshot.typing_status.phase === "stopping"}
              onClick={() =>
                request("command", { command: "text_typing_disable" }).catch(
                  onError,
                )
              }
            >
              Stop typing
            </button>
          )}
          <button
            title="Keep running in background"
            aria-label="Hide Deckforge"
            onClick={hide}
          >
            −
          </button>
        </div>
      </header>
      {snapshot.marketplace &&
        (snapshot.marketplace.busy ||
          snapshot.marketplace.pending ||
          snapshot.marketplace.review ||
          snapshot.marketplace.error) && (
          <div
            className={`banner ${snapshot.marketplace.error ? "error" : ""}`}
            role="status"
          >
            <span>
              {snapshot.marketplace.error || snapshot.marketplace.message}
            </span>
            <button
              onClick={() => {
                const key = `preferences:${snapshot.device}`;
                setFormDraft(key, { ...getFormDraft(key), tab: "Marketplace" });
                setPanel("preferences");
              }}
            >
              Marketplace
            </button>
          </div>
        )}
      {error && (
        <div className="banner error" role="alert">
          <span>{error}</span>
          <button aria-label="Dismiss error" onClick={() => setError("")}>
            ×
          </button>
        </div>
      )}
      <div className="workspace" data-profiles-collapsed={profilesCollapsed}>
        <aside id="profile-library" hidden={profilesCollapsed} className="profile-sidebar" aria-label="Profile library">
          <div className="section-heading">
            <h2>Profiles</h2>
            <button
              aria-label="New profile"
              title="New profile"
              onClick={() =>
                setLibraryEdit({
                  device: currentDevice,
                  kind: "profile",
                  name: "New profile",
                  operation: "create",
                })
              }
            >
              +
            </button>
          </div>
          <nav aria-label="Profiles">
            {snapshot.library.profiles.map((p) => (
              <button
                key={p.id}
                className={
                  "profile-item " + (p.id === profile?.id ? "active" : "")
                }
                aria-current={p.id === profile?.id ? "page" : undefined}
                disabled={p.compatible === false || editBusy || saving}
                title={
                  p.compatible === false
                    ? `This profile requires ${p.device_name ?? p.device_model ?? "another device model"}. Its controls are preserved.`
                    : p.device_name
                }
                onClick={() => run({ command: "profile_select", id: p.id })}
              >
                <span className="profile-symbol" aria-hidden="true">
                  <EditorIcon name="profile" />
                </span>
                <span>
                  {p.name}
                  {p.device_name && <small>{p.device_name}</small>}
                  {p.readonly && <small>Plugin managed</small>}
                  {snapshot.smart_profiles?.config.bindings[p.id] && (
                    <small
                      title={
                        snapshot.smart_profiles.config.bindings[p.id].value
                      }
                    >
                      Smart:{" "}
                      {snapshot.smart_profiles.config.bindings[p.id].name ||
                        snapshot.smart_profiles.config.bindings[p.id].value}
                    </small>
                  )}
                  {snapshot.smart_profiles?.config.fallback === p.id && (
                    <small>Default profile</small>
                  )}
                </span>
              </button>
            ))}
          </nav>
          <div className="sidebar-bottom">
            <p className="sidebar-label">Tools &amp; assets</p>
            <button onClick={chooseImport}>↓ Import profile</button>
            <button
              disabled={!profile || editBusy || saving}
              onClick={async () => {
                if (editBusy || saving) return;
                setEditBusy(true);
                try {
                  const path = await pick("export_profile");
                  if (path && (await run({ command: "export_profile", path })))
                    setNotice("Profile exported");
                } catch (e) {
                  onError(e);
                } finally {
                  setEditBusy(false);
                }
              }}
            >
              ↑ Export profile
            </button>
            <button type="button" onClick={() => setPanel("icons")}>Manage icon packs…</button>
            <button type="button" onClick={() => setPanel("composer")}>Icon designer…</button>
            <button type="button" onClick={() => setPanel("backups")}>Profile backups…</button>
            <details>
              <summary>Profile options</summary>
              <div className="menu-stack">
                <button
                  type="button"
                  disabled={
                    !profile ||
                    !snapshot.smart_profiles ||
                    profile.compatible === false
                  }
                  onClick={() => {
                    setError("");
                    setSmartEdit({
                      device: currentDevice,
                      deviceName: deviceName(snapshot),
                      profile: profile!.id,
                      profiles: structuredClone(snapshot.library.profiles),
                      expected: structuredClone(
                        snapshot.smart_profiles!.config,
                      ),
                      settings: structuredClone(
                        snapshot.smart_profiles!.config,
                      ),
                    });
                  }}
                >
                  Smart Profiles…
                </button>
                <button
                  type="button"
                  disabled={!profile}
                  onClick={openProfileCopy}
                >
                  Copy to device…
                </button>
                {(["rename", "duplicate", "delete"] as const).map(
                  (operation) => (
                    <button
                      key={operation}
                      disabled={
                        !profile || (readonly && operation !== "duplicate")
                      }
                      onClick={() =>
                        setLibraryEdit({
                          device: currentDevice,
                          kind: "profile",
                          id: profile!.id,
                          name:
                            profile!.name +
                            (operation === "duplicate" ? " copy" : ""),
                          operation,
                        })
                      }
                    >
                      {operation[0].toUpperCase() + operation.slice(1)} profile
                    </button>
                  ),
                )}
              </div>
            </details>
          </div>
        </aside>
        <main className="editor">
          <div className="editor-heading">
            <div>
              <p className="eyebrow">WORKSPACE EDITOR</p>
              <h1 title={profile?.name ?? "No profile"}>
                {profile?.name ?? "No profile"}
              </h1>
            </div>
            <div className="workspace-meta">
              <span className="workspace-device">{deviceName(snapshot)}</span>
              <span className="muted">
                {snapshot.slots.filter(isAssignableSlot).length -
                  overflow.length}{" "}
                assigned{" "}
                {snapshot.slots.filter(isAssignableSlot).length -
                  overflow.length ===
                1
                  ? "control"
                  : "controls"}
              </span>
            </div>
          </div>
          <div className="page-toolbar">
            <nav className="page-tabs" aria-label="Pages">
              {profile?.pages
                .filter((p) => !p.folder)
                .map((p, i) => (
                  <button
                    key={p.id}
                    className={
                      p.id === snapshot.library.active_page ? "active" : ""
                    }
                    aria-current={
                      p.id === snapshot.library.active_page ? "page" : undefined
                    }
                    onClick={() => run({ command: "page_select", id: p.id })}
                  >
                    <span>{i + 1}</span>
                    {p.name}
                  </button>
                ))}
              <button
                title="New page"
                aria-label="New page"
                disabled={readonly}
                onClick={() =>
                  setLibraryEdit({
                    device: currentDevice,
                    kind: "page",
                    name: "New page",
                    operation: "create",
                  })
                }
              >
                +
              </button>
            </nav>
            <div className="history-controls" aria-label="Edit history">
              <button
                type="button"
                title={
                  historyDirty
                    ? "Save or revert pending changes first"
                    : `Undo${snapshot.history?.undo ? ": " + snapshot.history.undo : ""} (Ctrl+Z)`
                }
                disabled={
                  !snapshot.history?.undo ||
                  saving ||
                  editBusy ||
                  selectingDevice ||
                  historyDirty
                }
                onClick={() => void reverseEdit(false)}
              >
                Undo
              </button>
              <button
                type="button"
                title={
                  historyDirty
                    ? "Save or revert pending changes first"
                    : `Redo${snapshot.history?.redo ? ": " + snapshot.history.redo : ""} (Ctrl+Shift+Z)`
                }
                disabled={
                  !snapshot.history?.redo ||
                  saving ||
                  editBusy ||
                  selectingDevice ||
                  historyDirty
                }
                onClick={() => void reverseEdit(true)}
              >
                Redo
              </button>
              {snapshot.history?.note && (
                <span
                  className="hint"
                  title={snapshot.history.note}
                  aria-label={snapshot.history.note}
                >
                  ⓘ
                </span>
              )}
            </div>
            <details className="page-menu">
              <summary aria-label="Page options">•••</summary>
              <div className="floating-menu">
                <button
                  onClick={() =>
                    run({ command: "page_select", id: profile?.pin_page })
                  }
                >
                  Pinned actions
                </button>
                {(["rename", "duplicate", "delete"] as const).map(
                  (operation) => (
                    <button
                      key={operation}
                      disabled={!page || readonly}
                      onClick={() =>
                        setLibraryEdit({
                          device: currentDevice,
                          kind: "page",
                          id: page!.id,
                          name:
                            page!.name +
                            (operation === "duplicate" ? " copy" : ""),
                          operation,
                        })
                      }
                    >
                      {operation[0].toUpperCase() + operation.slice(1)} page
                    </button>
                  ),
                )}
                {hasEncoderDisplay(snapshot) && (
                  <>
                    <button
                      disabled={!page || readonly || backgroundBusy}
                      onClick={() => void chooseBackground()}
                    >
                      Set display background…
                    </button>
                    <button
                      disabled={
                        !page ||
                        readonly ||
                        backgroundBusy ||
                        !snapshot.encoder_background_configured
                      }
                      onClick={() =>
                        run({
                          command: "page_background",
                          profile: profile?.id,
                          id: page?.id,
                          path: null,
                        })
                      }
                    >
                      Remove display background
                    </button>
                  </>
                )}
                <button
                  disabled={!page || readonly}
                  onClick={() =>
                    run({ command: "page_move", id: page?.id, direction: -1 })
                  }
                >
                  Move page left
                </button>
                <button
                  disabled={!page || readonly}
                  onClick={() =>
                    run({ command: "page_move", id: page?.id, direction: 1 })
                  }
                >
                  Move page right
                </button>
              </div>
            </details>
          </div>
          {(overflow.length > 0 || archivedOverflow.length > 0) && (
            <details className="layout-overflow">
              <summary>
                {overflow.length + archivedOverflow.length} saved controls
                outside this device layout
              </summary>
              <p>
                These assignments are preserved. They are not sent to this
                device.
              </p>
              <ul>
                {overflow.map((item) => (
                  <li key={item.context}>
                    <span>
                      {item.name} · {item.controller} {item.index + 1}
                    </span>
                    <button
                      type="button"
                      onClick={() =>
                        setSelected({
                          controller: item.controller,
                          index: item.index,
                        })
                      }
                    >
                      Inspect / copy
                    </button>
                  </li>
                ))}
                {archivedOverflow.map((item, index) => (
                  <li key={item.context ?? index}>
                    <details>
                      <summary>
                        {item.name ?? item.uuid ?? "Saved action"} ·{" "}
                        {item.controller ?? "Unknown control"}{" "}
                        {item.position ?? item.index ?? ""}
                      </summary>
                      <p>
                        {item.reason ??
                          "Original profile data is preserved; export the profile to retain this assignment."}
                      </p>
                      <pre>{JSON.stringify(item.raw ?? item, null, 2)}</pre>
                    </details>
                  </li>
                ))}
              </ul>
            </details>
          )}
          <div
            className="device-stage model-stage"
            role="group"
            aria-label="Device canvas"
            style={canvasStyle(snapshot)}
            data-dials={geometry(snapshot).dials > 0}
            data-infobar={snapshot.device_model === "neo"}
            data-key-images={hasKeyImages(snapshot)}
            data-rows={geometry(snapshot).rows}
            data-model={snapshot.device_model}
            data-encoder-display={hasEncoderDisplay(snapshot)}
          >
            {snapshot.library.folder_depth > 0 && (
              <button
                className="folder-back"
                onClick={() => run({ command: "folder_back" })}
              >
                ← Back from {page?.name ?? "folder"}
              </button>
            )}
            {snapshot.library.active_page === profile?.pin_page && (
              <div className="stage-label">
                Pinned actions · edit page visibility
              </div>
            )}
            <DeviceCanvas
              snapshot={snapshot}
              renderSlot={slotButton}
              onDialInput={(index, event, ticks) =>
                void run({
                  command:
                    event === "click" || event === "next"
                      ? "physical_dial_action"
                      : "input",
                  device: snapshot.device,
                  index,
                  event,
                  ticks,
                  physical: true,
                })
              }
              onPage={(direction) =>
                void run({ command: "page_step", direction })
              }
            />
            <p className="stage-hint">
              {hasKeyImages(snapshot)
                ? `Select a control to edit · Drag an action onto a ${geometry(snapshot).dials > 0 ? "key or dial" : snapshot.device_model === "neo" ? "key or the infobar" : "key"}`
                : "Software assignments · This device has no displays"}
            </p>
            {snapshot.screensaver?.active && (
              <div className="row">
                <span>Device sleeping</span>
                <button onClick={() => run({ command: "wake_device" })}>
                  Wake device
                </button>
              </div>
            )}
          </div>
          <section className="inspector" aria-label="Selected control">
            <header className="inspector-heading">
              <div className="inspector-title" key={slot?.context ?? `${selected.controller}:${selected.index}`}>
                <span className="eyebrow">
                  {controlName(selected.controller, snapshot).toUpperCase()}
                  {selected.controller === "Neo"
                    ? ""
                    : ` ${selected.index + 1}`}
                </span>
                <h2 title={slot?.name ?? "Choose an action"}>{slot?.name ?? "Choose an action"}</h2>
              </div>
              <div className="row">
                <ActionEdit
                  openRequest={editMenuRequest}
                  destinationAvailable={selectedAvailable}
                  slot={slot}
                  clipboard={snapshot.clipboard}
                  readonly={readonly}
                  busy={editBusy || saving}
                  onCopy={() => void clipboardAction("copy")}
                  onCut={() => void clipboardAction("cut")}
                  onPaste={() => void pasteAction()}
                  onImport={() => void shareAction("import")}
                  onExport={() => void shareAction("export")}
                  onRemove={() => void removeAction()}
                  onCancelCut={() => void cancelCut()}
                  onCreateLogic={
                    selected.controller === "Keypad" && slot?.uuid !== LOGIC
                      ? () => void assign(LOGIC)
                      : undefined
                  }
                />
                {slot && (
                  <>
                    {slot.controller !== "Neo" && (
                      <button
                        onClick={testPress}
                        disabled={!selectedAvailable || slot.plugin_disabled || containsDesktopTyping(slot) || (slot.uuid === "com.elgato.streamdeck.system.text" && draft?.settings?.isTypingMode === true)}
                      >
                        Test{" "}
                        {selected.controller === "Keypad" ? "press" : "push"}
                      </button>
                    )}
                    {slot.has_inspector && !slot.plugin_disabled && (
                      <button
                        className="primary"
                        onClick={() =>
                          run({
                            command: "open_inspector",
                            context: slot.context,
                          })
                        }
                      >
                        Plugin settings ↗
                      </button>
                    )}
                  </>
                )}
              </div>
            </header>
            {slot && containsDesktopTyping(slot) && (
              <p className="hint outside-selected">
                For typing, focus the destination app and press your Stream Deck
                key.
              </p>
            )}
            {!selectedAvailable && (
              <p className="warning outside-selected">
                This saved action lies outside the current device layout. You
                can inspect or copy it; hardware tests and assignment are
                unavailable here.
              </p>
            )}
            {!slot ? (
              <div className="empty-control-editor">
                <p>
                  Drag an action here, or select one from the library and choose
                  Assign.
                </p>
                {selected.controller === "Keypad" && (
                  <button
                    disabled={readonly || editBusy || saving}
                    onClick={() =>
                      runEdit({
                        command: "folder_create",
                        index: selected.index,
                        name: "New folder",
                      })
                    }
                  >
                    Create folder
                  </button>
                )}
              </div>
            ) : (
              draft && (
                <form
                  key={`${slot.context}:${resetKey}`}
                  ref={form}
                  onSubmit={(e) => {
                    e.preventDefault();
                    void save();
                  }}
                >
                  <fieldset
                    disabled={saving || editBusy}
                    className="inspector-fields"
                    aria-label="Action settings"
                  >
                    <fieldset
                      disabled={readonly}
                      className="inspector-edit-fields"
                    >
                      {slot.controller === "Encoder" &&
                      !hasEncoderDisplay(snapshot) ? (
                        <>
                          <p className="hint">
                            This dial has no display. Its action settings remain
                            editable.
                          </p>
                          {snapshot.device_model === "studio" && (
                            <p className="hint">
                              Studio LED and ring feedback is not supported.
                            </p>
                          )}
                          <PinOptions slot={slot} pages={profile?.pages ?? []} run={run} />
                        </>
                      ) : (
                        <>
                          {slot.controller === "Encoder" &&
                            hasEncoderDisplay(snapshot) && (
                              <EncoderAppearanceControls slot={slot} disabled={readonly || saving || editBusy} run={run}
                                onCustomize={() => {
                                  if (
                                    savedOnly(
                                      slot.context,
                                      "customizing its background",
                                    )
                                  )
                                    setCropEdit({
                                      context: slot.context,
                                      device: currentDevice,
                                      expected:
                                        slot.raw.Encoder?.background ?? null,
                                      frame: 0,
                                    });
                                }}
                              />
                            )}
                          <AppearanceEditor
                            key={`appearance:${snapshot.device}:${snapshot.device_model}:${slot.context}`}
                            slot={slot}
                            device={currentDevice}
                            draft={draft}
                            userTitleEnabled={
                              action?.user_title_enabled !== false
                            }
                            fallback={<ActionIcon action={action} />}
                            onError={onError}
                            onEdit={(state, patch, base) =>
                              setDrafts((previous) => ({
                                ...previous,
                                [slot.context]: editAppearance(
                                  previous[slot.context] ?? draftFor(slot),
                                  slot,
                                  state,
                                  patch,
                                  base,
                                ),
                              }))
                            }
                            onSelectState={(state) =>
                              setDrafts((previous) => ({
                                ...previous,
                                [slot.context]: {
                                  ...(previous[slot.context] ?? draftFor(slot)),
                                  appearanceState: state,
                                },
                              }))
                            }
                            onRefreshState={() =>
                              setDrafts((previous) => ({
                                ...previous,
                                [slot.context]: {
                                  ...(previous[slot.context] ?? draftFor(slot)),
                                  appearanceExpectedState: slot.state,
                                  revision: (previous[slot.context]?.revision ?? 0) + 1,
                                },
                              }))
                            }
                          >
                            <PinOptions slot={slot} pages={profile?.pages ?? []} run={run} />
                          </AppearanceEditor>
                        </>
                      )}
                      {slot.plugin_disabled ? (
                        <p className="warning">
                          This plugin is disabled. Its settings and draft are
                          preserved.{" "}
                          <button
                            type="button"
                            onClick={() => setPanel("plugins")}
                          >
                            Enable plugin in Plugins
                          </button>
                        </p>
                      ) : (
                        slot.available === false && (
                          <MissingPlugin
                            key={`${slot.context}:${slot.uuid}:${slot.raw.Plugin?.UUID ?? ""}`}
                            slot={slot}
                            openPlugins={() => setPanel("plugins")}
                          />
                        )
                      )}
                      {draft.dirty && draft.source !== sourceOf(slot) && (
                        <p className="warning">
                          The plugin changed this action while you were editing.
                          Your draft is kept; saving applies your changes.
                        </p>
                      )}
                      {snapshot.library.folder_depth > 0 &&
                        ![
                          "com.elgato.streamdeck.profile.openchild",
                          "com.elgato.streamdeck.page.next",
                          "com.elgato.streamdeck.page.previous",
                          "com.elgato.streamdeck.page.goto",
                          "com.elgato.streamdeck.page.indicator",
                        ].includes(slot.uuid) && (
                          <FolderExit
                            key={`folder-exit:${slot.context}`}
                            resetCount={
                              snapshot.slots.filter(
                                (s) =>
                                  !s.pinned &&
                                  s.context !== slot.context &&
                                  s.raw.AutoExit != null,
                              ).length
                            }
                            onReset={async () => {
                              if (
                                snapshot.slots.some((s) =>
                                  hasUnsaved(s.context),
                                )
                              ) {
                                onError(
                                  new Error(
                                    "Save or revert this folder's action drafts before resetting overrides.",
                                  ),
                                );
                                return;
                              }
                              if (
                                await run({
                                  command: "folder_exit_reset",
                                  context: slot.context,
                                  page: snapshot.library.active_page,
                                  confirm: true,
                                })
                              )
                                setNotice(
                                  "Action overrides reset to the folder default",
                                );
                            }}
                            raw={draft.raw}
                            parent={
                              snapshot.slots.find(
                                (s) =>
                                  s.uuid ===
                                  "com.elgato.streamdeck.profile.backtoparent",
                              )?.raw
                            }
                            back={
                              slot.uuid ===
                              "com.elgato.streamdeck.profile.backtoparent"
                            }
                            onChange={(update) =>
                              setDrafts((previous) => {
                                const latest =
                                  previous[slot.context] ?? draftFor(slot);
                                return {
                                  ...previous,
                                  [slot.context]: editDraft(latest, {
                                    raw: update(latest.raw),
                                  }),
                                };
                              })
                            }
                          />
                        )}
                    </fieldset>
                    {isContainer(slot.uuid) ? (
                      <Sequence
                        onCustomizeBackground={(child) => {
                          if (
                            !readonly &&
                            !saving &&
                            !editBusy &&
                            savedOnly(
                              slot.context,
                              "customizing child background",
                            )
                          )
                            setCropEdit({
                              context: child.context,
                              device: currentDevice,
                              expected: child.raw.Encoder?.background ?? null,
                              frame: 0,
                            });
                        }}
                        onAppearance={(child) => {
                          if (
                            !readonly &&
                            !saving &&
                            !editBusy &&
                            savedOnly(slot.context, "editing child appearance")
                          )
                            setChildAppearance({
                              id: newId(),
                              context: child.context,
                              root: slot.context,
                              device: currentDevice,
                              draft: reconcileDraft(undefined, child),
                            });
                        }}
                        typingStatus={snapshot.typing_status}
                        readOnly={readonly}
                        clipboard={snapshot.clipboard}
                        clipboardRun={containerClipboard}
                        clipboardReady={
                          !hasUnsaved(slot.context) && !saving && !editBusy
                        }
                        folderPages={folderPages}
                        encoderDisplay={hasEncoderDisplay(snapshot)}
                        device={currentDevice}
                        mixer={snapshot.mixer?.config}
                        scope={slot.context}
                        runtime={slot}
                        run={run}
                        key={slot.context}
                        raw={draft.raw}
                        uuid={slot.uuid}
                        onChange={(raw) => change({ raw })}
                        actions={snapshot.actions}
                        outputs={snapshot.audio_outputs}
                        onError={onError}
                      />
                    ) : (
                      <fieldset
                        disabled={readonly}
                        className="inspector-edit-fields"
                      >
                        <SettingsFields
                          folderPages={folderPages}
                          device={currentDevice}
                          mixer={snapshot.mixer?.config}
                          editorKey={slot.context}
                          key={slot.context}
                          uuid={slot.uuid}
                          controller={slot.controller}
                          settings={draft.settings}
                          onChange={(settings) => change({ settings })}
                          outputs={snapshot.audio_outputs}
                          onError={onError}
                        />
                      </fieldset>
                    )}
                  </fieldset>
                  {slot.uuid === "com.deckforge.system.command" && (
                    <CommandOutput
                      key={slot.context}
                      slot={slot}
                      device={currentDevice}
                    />
                  )}
                  {slot.uuid === "com.elgato.streamdeck.system.text" &&
                    draft.settings?.isTypingMode === true && (
                      <TypingAccess
                        status={snapshot.typing_status}
                        onError={onError}
                      />
                    )}
                  <footer className="inspector-footer" data-dirty={draft.dirty}>
                    <div className="row">
                      <button
                        type="submit"
                        className="primary"
                        disabled={
                          !draft.dirty ||
                          readonly ||
                          saving ||
                          editBusy ||
                          appearanceStale ||
                          hasTextDrafts(slot.context)
                        }
                      >
                        {saving ? "Saving…" : "Save changes"}
                      </button>
                      <button
                        type="button"
                        disabled={saving || (!draft.dirty && !hasTextDrafts(slot.context))}
                        onClick={() => {
                          clearTextDrafts(slot.context);
                          setDrafts((prev) => ({ ...prev, [slot.context]: draftFor(slot) }));
                          setResetKey((key) => key + 1);
                        }}
                      >
                        Revert
                      </button>
                      <span className="hint">
                        {hasTextDrafts(slot.context)
                          ? "Unapplied text in editor"
                          : draft.dirty
                            ? "Unsaved draft"
                            : "Saved"}
                      </span>
                    </div>
                    <button
                      type="button"
                      className="danger quiet"
                      disabled={readonly || saving || editBusy}
                      onClick={() => void removeAction()}
                    >
                      Remove action
                    </button>
                  </footer>
                </form>
              )
            )}
            {slot?.controller === "Encoder" &&
              selectedAvailable &&
              !slot.plugin_disabled && (
                <div className="test-controls">
                  <span>Test dial</span>
                  {[-1, 1].map((ticks) => (
                    <button
                      key={ticks}
                      onClick={() =>
                        run({
                          command: "input",
                          event: "dialRotate",
                          index: slot.index,
                          ticks,
                        })
                      }
                    >
                      {ticks < 0 ? "↶ Turn left" : "Turn right ↷"}
                    </button>
                  ))}
                  {hasTouchscreen(snapshot) && (
                    <button
                      onClick={() =>
                        run({
                          command: "input",
                          event: "touchTap",
                          index: slot.index,
                        })
                      }
                    >
                      Tap screen
                    </button>
                  )}
                  {hasTouchscreen(snapshot) && (
                    <button
                      onClick={() =>
                        run({
                          command: "input",
                          event: "touchTap",
                          index: slot.index,
                          hold: true,
                        })
                      }
                    >
                      Hold screen
                    </button>
                  )}
                  {slot.uuid === STACK &&
                    slot.stack_children?.map((child, i) => (
                      <button
                        key={child.context}
                        onClick={() =>
                          run({
                            command: "stack_select",
                            context: slot.context,
                            index: i,
                          })
                        }
                      >
                        {child.name}
                      </button>
                    ))}
                </div>
              )}
          </section>
        </main>
        <aside className="action-sidebar" aria-label="Action library">
          <div className="section-heading">
            <h2><EditorIcon name="assets" />Action library</h2>
            <span className="count">{visible.length}</span>
          </div>
          <label className="search">
            <EditorIcon name="search" />
            <span className="sr-only">Search actions</span>
            <input
              ref={searchRef}
              type="search"
              placeholder="Search actions…"
              aria-keyshortcuts="Control+f"
              value={search}
              onChange={(e) => changeSearch(e.target.value)}
            />
            <kbd aria-hidden="true">Ctrl F</kbd>
          </label>
          <div className="segmented controller-filter">
            {(["All", ...availableControllers] as const).map((value) => (
              <button
                key={value}
                aria-pressed={filter === value}
                onClick={() => setFilter(value)}
              >
                {value === "Keypad"
                  ? "Keys"
                  : value === "Encoder"
                    ? "Dials"
                    : value === "Neo"
                      ? "Infobar"
                      : value}
              </button>
            ))}
          </div>
          {categories.length > 0 && (
            <div className="category-tools">
              <span>
                {categoryQuery
                  ? `${visible.length} result${visible.length === 1 ? "" : "s"}`
                  : `${categories.length} categor${categories.length === 1 ? "y" : "ies"}`}
              </span>
              <button
                type="button"
                onClick={() => {
                  const next = allCategoriesClosed
                    ? closedCategories.filter(
                        (value) => !categories.includes(value),
                      )
                    : [...new Set([...closedCategories, ...categories])];
                  if (categoryQuery)
                    setSearchCollapse({
                      query: categoryQuery,
                      categories: next,
                    });
                  else setCollapsedCategories(next);
                }}
              >
                {allCategoriesClosed ? "Expand all" : "Collapse all"}
              </button>
            </div>
          )}
          <div className="action-list">
            {categories.map((category) => (
              <details
                key={category}
                open={!closedCategories.includes(category)}
              >
                <summary
                  aria-label={`${category} actions`}
                  onClick={(event) => {
                    event.preventDefault();
                    toggleCategory(category);
                  }}
                >
                  {category}
                  <span>
                    {visible.filter((a) => a.category === category).length}
                  </span>
                </summary>
                {visible
                  .filter((a) => a.category === category)
                  .map((a) => (
                    <div
                      className={`library-action${a.enabled === false ? " plugin-disabled" : ""}`}
                      title={
                        a.enabled === false
                          ? "Enable this plugin in Plugins to assign its actions."
                          : a.tooltip
                      }
                      aria-disabled={a.enabled === false}
                      key={a.uuid}
                      draggable={!readonly && a.enabled !== false}
                      onDragStart={(event) => {
                        if (readonly || a.enabled === false) {
                          event.preventDefault();
                          return;
                        }
                        event.dataTransfer.setData(
                          "application/x-deckforge-action",
                          a.uuid,
                        );
                        event.dataTransfer.setData(
                          "text/plain",
                          a.name || a.uuid,
                        );
                        event.dataTransfer.effectAllowed = "copy";
                      }}
                    >
                      <ActionIcon action={a} />
                      <div className="action-copy">
                        <strong>{a.name}</strong>
                        <small>
                          {a.enabled === false ? "Disabled · " : ""}
                          {a.controllers
                            .filter((c) => availableControllers.includes(c))
                            .map((c) => controlName(c, snapshot))
                            .join(" · ")}
                        </small>
                      </div>
                      <button
                        title={`Assign ${a.name} to selected ${selected.controller === "Keypad" ? "key" : "dial"}`}
                        aria-label={`Assign ${a.name}`}
                        disabled={
                          readonly ||
                          !selectedAvailable ||
                          !allowed(a, selected.controller)
                        }
                        onClick={() => assign(a.uuid)}
                      >
                        +
                      </button>
                    </div>
                  ))}
              </details>
            ))}
            {!visible.length && (
              <div className="empty">
                <h3>No matching actions</h3>
                <p>Try another search or install a plugin.</p>
                <button
                  onClick={() => {
                    changeSearch("");
                    setFilter("All");
                  }}
                >
                  Clear filters
                </button>
              </div>
            )}
          </div>
          <button
            className="install-footer"
            onClick={() => setPanel("plugins")}
          >
            ＋ Install a plugin
          </button>
        </aside>
      </div>
      <footer className="statusbar">
        <span role="status">
          <span className="status-indicator" aria-hidden="true" />
          {notice || snapshot.system_status || "Ready"}
        </span>
        <div className="row">
          {Array.isArray(snapshot.multi_runs) &&
            snapshot.multi_runs.length > 0 && (
              <button onClick={() => run({ command: "multi_cancel" })}>
                Stop sequences
              </button>
            )}
          {Object.keys(snapshot.audio_active ?? {}).length > 0 && (
            <button onClick={() => run({ command: "soundboard_stop" })}>
              Stop audio
            </button>
          )}
          <button onClick={() => setPanel("logs")}>Activity log</button>
        </div>
      </footer>
      {(panel === "backups" || backupReview) && (
        <ProfileBackups
          review={backupReview}
          onClose={() => {
            setDismissedBackupReview(backupReview?.review_id);
            setPanel(null);
            if (backupReview) void refreshSnapshot().catch(onError);
          }}
          onRestored={async () => {
            setDismissedBackupReview(backupReview?.review_id);
            importTextDrafts(Object.fromEntries(
              Object.entries(exportTextDrafts()).filter(([key]) => key.startsWith("global-font-settings:")),
            ));
            importFormDrafts(Object.fromEntries(
              Object.entries(exportFormDrafts()).filter(([key]) => !key.startsWith("icon-composer:") || key === "icon-composer:global"),
            ));
            setResetKey((key) => key + 1);
            setDrafts({});
            setSelections({});
            setLibraryEdit(null);
            setCopyProfile(null);
            setCropEdit(null);
            setSmartEdit(null);
            setActionFileChoice(null);
            setChildAppearance(null);
            setTextRevision((v) => v + 1);
            await refreshSnapshot();
          }}
        />
      )}
      {!backupReview && panel === "composer" && (
        <IconComposer
          draftKey="icon-composer:global"
          onClose={() => setPanel(null)}
        />
      )}
      {snapshot.pending_icon_pack_review ? (
        <IconLibrary
          key={snapshot.pending_icon_pack_review.id}
          pending={snapshot.pending_icon_pack_review}
          onClose={() => setPanel(null)}
        />
      ) : (
        panel === "icons" && <IconLibrary onClose={() => setPanel(null)} />
      )}
      {!backupReview &&
        panel &&
        panel !== "icons" &&
        panel !== "composer" &&
        panel !== "backups" && (
          <Modal
            wide={panel === "plugins" || panel === "logs" || panel === "mixer"}
            className={
              panel === "mixer"
                ? "mixer-dialog"
                : panel === "plugins"
                  ? "plugins-dialog"
                  : undefined
            }
            title={
              panel === "mixer"
                ? "Audio mixer"
                : panel === "plugins"
                  ? "Plugins"
                  : panel === "preferences"
                    ? "Preferences"
                    : "Activity log"
            }
            onClose={() => setPanel(null)}
          >
            {panel === "mixer" ? (
              <AudioMixer snapshot={snapshot.mixer} run={run} error={error} />
            ) : panel === "plugins" ? (
              <Plugins
                snapshot={snapshot}
                run={run}
                onError={onError}
                error={error}
              />
            ) : panel === "preferences" ? (
              <Preferences
                key={`${snapshot.device}:${snapshot.device_model}`}
                snapshot={snapshot}
                run={run}
                onError={onError}
                error={error}
              />
            ) : (
              <pre className="logs">
                {snapshot.logs.join("\n") || "No activity yet."}
              </pre>
            )}
          </Modal>
        )}
      {snapshot.pending_action_file && (
        <ActionFileChooser
          pending={snapshot.pending_action_file}
          choice={
            actionFileChoice?.id === snapshot.pending_action_file.id
              ? actionFileChoice
              : { id: snapshot.pending_action_file.id, root: 0, query: "" }
          }
          deviceName={
            snapshot.devices?.find(
              (d) => d.id === snapshot.pending_action_file?.device,
            )?.name || snapshot.pending_action_file.device
          }
          actions={snapshot.actions}
          busy={editBusy || saving}
          error={error}
          onChange={(choice) => {
            setActionFileChoice(choice);
            setError("");
          }}
          onChoose={() => void finishActionFile()}
          onClose={() => void finishActionFile(true)}
        />
      )}
      {smartEdit && (
        <SmartProfiles
          draft={smartEdit}
          status={snapshot.smart_profiles}
          busy={smartBusy}
          error={error}
          onChange={setSmartEdit}
          onError={onError}
          onClose={() => setSmartEdit(null)}
          onSave={async () => {
            const edit = smartEdit;
            setSmartBusy(true);
            try {
              if (
                await run(
                  {
                    command: "smart_config",
                    settings: edit.settings,
                    expected: edit.expected,
                  },
                  edit.device,
                )
              ) {
                setSmartEdit(null);
                setNotice("Smart Profile settings saved");
              }
            } finally {
              setSmartBusy(false);
            }
          }}
        />
      )}
      {childAppearance &&
        (() => {
          const root =
            snapshot.device === childAppearance.device
              ? snapshot.slots.find((s) => s.context === childAppearance.root)
              : undefined;
          const child = root
            ? findChild(root, childAppearance.context)
            : undefined;
          return (
            <ChildAppearance
              key={`${childAppearance.device}:${childAppearance.context}`}
              edit={childAppearance}
              slot={child}
              readOnly={readonly}
              userTitleEnabled={
                snapshot.actions.find((a) => a.uuid === child?.uuid)
                  ?.user_title_enabled !== false
              }
              onDraft={(update) =>
                setChildAppearance((previous) =>
                  previous?.id === childAppearance.id
                    ? { ...previous, draft: update(previous.draft) }
                    : previous,
                )
              }
              onClose={() => setChildAppearance(null)}
              onSaved={async (complete) => {
                await refreshSnapshot();
                if (complete) {
                  setChildAppearance(null);
                  setNotice("Child appearance saved");
                }
              }}
            />
          );
        })()}
      {cropEdit && (
        <ImageCropper
          edit={cropEdit}
          onChange={(update) => setCropEdit((previous) => previous && update(previous))}
          onClose={() => setCropEdit(null)}
          onSaved={() =>
            void refreshSnapshot().catch(onError)
          }
        />
      )}
      {copyProfile && (
        <ProfileCopyDialog
          draft={copyProfile}
          busy={copyingProfile}
          error={error}
          onChange={setCopyProfile}
          onSubmit={() => void submitProfileCopy()}
          onClose={() => setCopyProfile(null)}
        />
      )}
      {libraryEdit && (
        <Modal
          title={`${libraryEdit.operation[0].toUpperCase() + libraryEdit.operation.slice(1)} ${libraryEdit.kind}`}
          closeDisabled={editBusy}
          onClose={() => setLibraryEdit(null)}
        >
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (
                await runEdit(
                  {
                    command: `${libraryEdit.kind}_${libraryEdit.operation}`,
                    id: libraryEdit.id,
                    name: libraryEdit.name.trim(),
                  },
                  libraryEdit.device ?? currentDevice,
                )
              )
                setLibraryEdit(null);
            }}
          >
            {libraryEdit.operation === "delete" ? (
              <p>Delete “{libraryEdit.name}” and its assignments?</p>
            ) : (
              <Field label="Name">
                <input
                  required
                  autoFocus
                  value={libraryEdit.name}
                  onChange={(e) =>
                    setLibraryEdit({ ...libraryEdit, name: e.target.value })
                  }
                />
              </Field>
            )}
            <div className="row">
              <button
                type="submit"
                disabled={editBusy || saving}
                className={
                  libraryEdit.operation === "delete" ? "danger" : "primary"
                }
              >
                {libraryEdit.operation === "delete" ? "Delete" : "Save"}
              </button>
              <button type="button" disabled={editBusy} onClick={() => setLibraryEdit(null)}>
                Cancel
              </button>
            </div>
          </form>
        </Modal>
      )}
    </div>
  );
}
