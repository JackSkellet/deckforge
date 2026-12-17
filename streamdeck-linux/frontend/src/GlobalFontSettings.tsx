import { useEffect, useState } from "react";
import { request } from "./bridge";
import { Check, Field, NumberField, SelectField } from "./Fields";
import {
  getFormDraft,
  setFormDraft,
  clearTextDrafts,
  hasTextDrafts,
} from "./transient";
import type { RecordValue, TitleParameters } from "./model";

export interface FontPreferences {
  keys: Required<TitleParameters>;
  dials: { showTitle: boolean; titleColor: string };
}
interface Edit {
  value: FontPreferences;
  base: FontPreferences;
  dirty: boolean;
}
const scope = "global-font-settings";
function DefaultColour({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <Field label={label}>
      <span className="colour-control">
        <input
          aria-label={`Choose ${label.toLowerCase()}`}
          type="color"
          value={
            /^#?[0-9a-f]{6}$/i.test(value)
              ? `#${value.replace(/^#/, "")}`
              : "#ffffff"
          }
          onChange={(event) => onChange(event.target.value)}
        />
        <input
          aria-label={`${label} value`}
          required
          pattern="#?[0-9a-fA-F]{6}"
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      </span>
    </Field>
  );
}
export function GlobalFontSettings({
  value,
  run,
  onError,
}: {
  value: FontPreferences;
  run: (payload: RecordValue) => Promise<boolean>;
  onError: (error: unknown) => void;
}) {
  const [edit, setEdit] = useState<Edit>(
    () => getFormDraft(scope) ?? { value, base: value, dirty: false },
  );
  const [fonts, setFonts] = useState<string[]>([]),
    [busy, setBusy] = useState(false),
    [reset, setReset] = useState(0);
  useEffect(() => {
    if (!edit.dirty && JSON.stringify(value) !== JSON.stringify(edit.base))
      setEdit((previous) => ({ ...previous, value, base: value }));
  }, [value]);
  useEffect(() => setFormDraft(scope, edit), [edit]);
  useEffect(() => {
    let active = true;
    request<string[]>("fonts")
      .then((v) => {
        if (active) setFonts(v);
      })
      .catch(onError);
    return () => {
      active = false;
    };
  }, []);
  function change(part: "keys" | "dials", field: string, next: unknown) {
    setEdit((previous) => ({
      ...previous,
      dirty: true,
      value: {
        ...previous.value,
        [part]: { ...previous.value[part], [field]: next },
      },
    }));
  }
  async function apply() {
    if (busy || !edit.dirty) return;
    if (hasTextDrafts(scope)) {
      onError(
        new Error(
          "Complete or revert the pending font fields before applying.",
        ),
      );
      return;
    }
    setBusy(true);
    try {
      if (
        await run({
          command: "font_preferences",
          preferences: edit.value,
          expected: edit.base,
        })
      )
        setEdit((previous) => ({
          ...previous,
          base: previous.value,
          dirty: false,
        }));
    } finally {
      setBusy(false);
    }
  }
  const family = edit.value.keys.fontFamily;
  const families = [...new Set([family, ...fonts])].filter(Boolean).sort();
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void apply();
      }}
      aria-label="Global font settings"
    >
      <p className="hint">
        Set the default appearance for key titles and dial titles. Custom action
        styles stay unchanged.
      </p>
      {edit.dirty && JSON.stringify(value) !== JSON.stringify(edit.base) && (
        <p role="status" className="warning">
          Global settings changed while this draft was open. Revert to review
          the latest settings.
        </p>
      )}
      <fieldset disabled={busy} key={reset}>
        <legend>Keys</legend>
        <div className="appearance-grid">
          <SelectField
            label="Default font family"
            value={family}
            options={[
              ["", "Default"],
              ...families.map((v) => [v, v] as [string, string]),
            ]}
            onChange={(v) => change("keys", "fontFamily", v)}
          />
          <NumberField
            editorKey={scope}
            label="Default font size"
            min={1}
            max={96}
            step="any"
            value={edit.value.keys.fontSize}
            onChange={(v) => change("keys", "fontSize", v)}
          />
          <SelectField
            label="Default font style"
            value={edit.value.keys.fontStyle}
            options={[
              ["Regular", "Regular"],
              ["Bold", "Bold"],
              ["Italic", "Italic"],
              ["Bold Italic", "Bold Italic"],
            ]}
            onChange={(v) => change("keys", "fontStyle", v)}
          />
          <SelectField
            label="Default title alignment"
            value={edit.value.keys.titleAlignment}
            options={[
              ["top", "Top"],
              ["middle", "Middle"],
              ["bottom", "Bottom"],
            ]}
            onChange={(v) => change("keys", "titleAlignment", v)}
          />
          <DefaultColour
            label="Default key title colour"
            value={edit.value.keys.titleColor}
            onChange={(value) => change("keys", "titleColor", value)}
          />
        </div>
        <div className="row">
          <Check
            label="Show key titles"
            checked={edit.value.keys.showTitle}
            onChange={(v) => change("keys", "showTitle", v)}
          />
          <Check
            label="Underline key titles"
            checked={edit.value.keys.fontUnderline}
            onChange={(v) => change("keys", "fontUnderline", v)}
          />
        </div>
      </fieldset>
      <fieldset disabled={busy}>
        <legend>Dials</legend>
        <Check
          label="Show dial titles"
          checked={edit.value.dials.showTitle}
          onChange={(v) => change("dials", "showTitle", v)}
        />
        <DefaultColour
          label="Default dial title colour"
          value={edit.value.dials.titleColor}
          onChange={(value) => change("dials", "titleColor", value)}
        />
      </fieldset>
      <div className="row">
        <button type="submit" disabled={busy || !edit.dirty}>
          Apply font defaults
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            clearTextDrafts(scope);
            setEdit({ value, base: value, dirty: false });
            setReset((n) => n + 1);
          }}
        >
          Revert font changes
        </button>
      </div>
    </form>
  );
}
