import { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { api, type Licence } from "../api";
import { allowanceText, freeAllowance, FULL_PRICE, GET_FULL_VERSION } from "../pricing";

/** What the full version adds, where to get it, and where to enter a key. */
export function UnlockSheet({
  licence,
  onClose,
  onActivated,
}: {
  licence: Licence;
  onClose: () => void;
  onActivated: (licence: Licence) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [key, setKey] = useState("");
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // A native modal dialog: it traps focus, closes on Escape and returns focus by itself.
  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  async function activate() {
    setChecking(true);
    setError(null);
    try {
      onActivated(await api.activateLicence(key));
    } catch (activationError) {
      setError(String(activationError));
    } finally {
      setChecking(false);
    }
  }

  return (
    <dialog ref={dialog} className="review-sheet unlock-sheet" aria-labelledby="unlock-title" onClose={onClose}>
      <button className="icon-button sheet-close" aria-label="Close" onClick={onClose}>
        <X size={16} />
      </button>
      <h2 id="unlock-title" className="sheet-title">
        The full version
      </h2>
      <p className="unlock-price">
        <b>{FULL_PRICE} once.</b> No subscription, no account.
      </p>
      <ul className="unlock-list">
        <li>
          <b>Remove as much as you like.</b> The free version stops at {freeAllowance(licence)} in total.
          {licence.allowanceLeft !== null && ` ${allowanceText(licence)}`}
        </li>
        <li>
          <b>Open every suggestion:</b> unused apps, leftovers of deleted apps, old backups, large old files.
        </li>
        <li>
          <b>Developer clean-up:</b> build folders, simulators, model stores.
        </li>
        <li>
          <b>Space macOS uses without showing you:</b> remove backup snapshots, rebuild an oversized Spotlight index.
        </li>
        <li>
          <b>See what grew</b> since your last scan.
        </li>
        <li>
          <b>Low-disk warning</b> before your Mac runs out of space.
        </li>
      </ul>
      <button className="button button-primary button-large" onClick={() => api.openPurchasePage().catch(() => undefined)}>
        {GET_FULL_VERSION} (opens your browser)
      </button>
      <label className="unlock-key">
        Your key arrives by email; paste it below
        <textarea
          value={key}
          rows={3}
          spellCheck={false}
          onChange={(event) => setKey(event.target.value)}
          placeholder="License key"
        />
      </label>
      {error && (
        <p className="inline-error" role="alert">
          {error}
        </p>
      )}
      <div className="sheet-actions">
        <button className="button button-quiet" onClick={onClose}>
          Not now
        </button>
        <button className="button button-primary" onClick={activate} disabled={checking || key.trim() === ""}>
          {checking ? "Checking…" : "Use this key"}
        </button>
      </div>
    </dialog>
  );
}
