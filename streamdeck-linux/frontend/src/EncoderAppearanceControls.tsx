import { useState } from "react";
import type { RecordValue, Slot } from "./model";

export function EncoderAppearanceControls({
  slot,
  disabled = false,
  onCustomize,
  run,
}: {
  slot: Slot;
  disabled?: boolean;
  onCustomize: () => void;
  run: (payload: RecordValue) => Promise<boolean>;
}) {
  const [pending, setPending] = useState(false);
  const locked = disabled || pending;
  async function update(field: string, value: unknown) {
    if (locked) return;
    setPending(true);
    try {
      await run({
        command: "encoder_appearance",
        context: slot.context,
        field,
        expected: slot.raw.Encoder?.[field] ?? null,
        value,
      });
    } finally {
      setPending(false);
    }
  }
  return (
    <div
      className="encoder-appearance-controls"
      role="group"
      aria-label="Dial appearance"
    >
      <button type="button" disabled={locked} onClick={onCustomize}>
        Customize background…
      </button>
      <button
        type="button"
        disabled={locked || !slot.raw.Encoder?.background}
        onClick={() => update("background", null)}
      >
        Remove background
      </button>
      <label>
        <input
          type="checkbox"
          disabled={locked}
          checked={slot.raw.Encoder?.IconVisible !== false}
          onChange={(event) => update("IconVisible", event.target.checked)}
        />{" "}
        Show feedback icon
      </label>
    </div>
  );
}
