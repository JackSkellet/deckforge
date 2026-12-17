import { useState } from "react";
import { AppearanceEditor } from "./Appearance";
import { Modal } from "./Panels";
import { command } from "./bridge";
import { newId } from "./ids";
import { clearTextDrafts, hasTextDrafts } from "./transient";
import {
  editAppearance,
  hasAppearanceEdits,
  reconcileDraft,
  saveRequests,
  STACK,
  TRIGGER,
  LOGIC,
  type Draft,
  type Slot,
} from "./model";

export interface ChildAppearanceEdit {
  id: string;
  context: string;
  root: string;
  device: string;
  draft: Draft;
}
export function findChild(slot: Slot, context: string): Slot | undefined {
  if (slot.context === context) return slot;
  const children =
    slot.uuid === STACK
      ? (slot.stack_children ?? [])
      : slot.uuid === TRIGGER || slot.uuid === LOGIC
        ? (slot.trigger_children ?? [])
        : (slot.multi_children ?? []).flat();
  for (const child of children) {
    if (!child) continue;
    const found = findChild(child, context);
    if (found) return found;
  }
}
export function ChildAppearance({
  edit,
  slot,
  readOnly,
  userTitleEnabled,
  onDraft,
  onSaved,
  onClose,
}: {
  edit: ChildAppearanceEdit;
  slot?: Slot;
  readOnly: boolean;
  userTitleEnabled: boolean;
  onDraft: (update: (draft: Draft) => Draft) => void;
  onSaved: (complete?: boolean) => Promise<void>;
  onClose: () => void;
}) {
  const [reset, setReset] = useState(0);
  const scope = `${edit.context}/appearance`;
  const close = () => {
    clearTextDrafts(scope);
    onClose();
  };
  const [saving, setSaving] = useState(false),
    [error, setError] = useState("");
  const draft = slot ? reconcileDraft(edit.draft, slot) : edit.draft;
  const stale =
    !!slot &&
    hasAppearanceEdits(draft) &&
    draft.appearanceExpectedState !== slot.state;
  const fail = (error: unknown) =>
    setError(error instanceof Error ? error.message : String(error));
  async function save() {
    if (!slot || readOnly || stale || saving || !draft.dirty) return;
    if (hasTextDrafts(scope)) {
      setError(
        "Complete or revert the pending appearance fields before saving.",
      );
      return;
    }
    setSaving(true);
    setError("");
    let committed = false;
    let complete = false;
    try {
      const group = newId();
      for (const payload of saveRequests(slot, draft, userTitleEnabled)) {
        await command({ ...payload, history_group: group }, edit.device);
        committed = true;
        onDraft((current) => {
          const edits = { ...current.appearanceEdits };
          const bases = { ...current.appearanceBases };
          delete edits[payload.state];
          delete bases[payload.state];
          return { ...current, appearanceEdits: edits, appearanceBases: bases };
        });
      }
      complete = true;
      clearTextDrafts(scope);
    } catch (error) {
      fail(error);
    } finally {
      try {
        if (committed || complete) await onSaved(complete);
      } catch (error) {
        fail(error);
      } finally {
        setSaving(false);
      }
    }
  }
  return (
    <Modal title="Child appearance" wide onClose={close} closeDisabled={saving}>
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {!slot ? (
        <p role="status">
          This action is no longer visible. Return to its page to continue
          editing, or cancel this draft.
        </p>
      ) : (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <p className="hint">{slot.name}. Changes apply to this child only.</p>
          <fieldset
            disabled={saving || readOnly}
            className="sequence-edit-fields"
          >
            <AppearanceEditor
              key={reset}
              slot={slot}
              device={edit.device}
              draft={draft}
              userTitleEnabled={userTitleEnabled}
              onError={fail}
              onEdit={(state, patch, base) =>
                onDraft((previous) =>
                  editAppearance(
                    reconcileDraft(previous, slot),
                    slot,
                    state,
                    patch,
                    base,
                  ),
                )
              }
              onSelectState={(state) =>
                onDraft((previous) => ({
                  ...reconcileDraft(previous, slot),
                  appearanceState: state,
                }))
              }
              onRefreshState={() =>
                onDraft((previous) => ({
                  ...previous,
                  appearanceExpectedState: slot.state,
                }))
              }
            />
          </fieldset>
          <div className="row">
            <button
              type="submit"
              disabled={saving || readOnly || stale || !draft.dirty}
            >
              Save appearance
            </button>
            <button
              type="button"
              disabled={saving || (!draft.dirty && !hasTextDrafts(scope))}
              onClick={() => {
                clearTextDrafts(scope);
                onDraft(() => reconcileDraft(undefined, slot));
                setReset((n) => n + 1);
              }}
            >
              Revert
            </button>
          </div>
        </form>
      )}
      <div className="row">
        <button type="button" disabled={saving} onClick={close}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}
