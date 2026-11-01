import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { check } from "@tauri-apps/plugin-updater";
import { Lock, ShieldCheck } from "lucide-react";
import { api, type Licence } from "../api";
import { displayPath } from "../format";
import { allowanceText, FULL_PRICE, GET_FULL_VERSION } from "../pricing";
import { MemoryWatchSwitch } from "./MemoryScreen";

const HISTORY_FILE = "~/Library/Application Support/StorageJanitor/history.jsonl";
const LOW_DISK_WARNING =
  "Checks once an hour in the background, without keeping StorageJanitor open, and shows a notification when less than a tenth of the disk is available.";

/** The few choices worth making, plus where things live. */
export function SettingsScreen({
  alwaysTrash,
  onAlwaysTrash,
  fullDiskAccess,
  onAllowAccess,
  home,
  licence,
  onUnlock,
  onLicenceChanged,
  exclusions,
  onAllowAgain,
}: {
  /** Folders the user asked never to have suggested. */
  exclusions: string[];
  onAllowAgain: (path: string) => void;
  licence: Licence;
  onUnlock: () => void;
  onLicenceChanged: () => void;
  alwaysTrash: boolean;
  onAlwaysTrash: (value: boolean) => void;
  fullDiskAccess: boolean | null;
  onAllowAccess: () => void;
  home: string;
}) {
  const [version, setVersion] = useState("");
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [licenceError, setLicenceError] = useState<string | null>(null);
  const [warning, setWarning] = useState(false);
  const [warningError, setWarningError] = useState<string | null>(null);
  const [revealError, setRevealError] = useState<string | null>(null);

  useEffect(() => {
    api
      .lowDiskWarning()
      .then((enabled) => setWarning(enabled === true))
      .catch(() => undefined);
  }, []);

  function toggleWarning(enabled: boolean) {
    setWarningError(null);
    api
      .setLowDiskWarning(enabled)
      .then(setWarning)
      .catch((toggleFailure) => setWarningError(String(toggleFailure)));
  }

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => undefined);
  }, []);

  async function checkForUpdates() {
    setUpdateStatus("Checking…");
    try {
      const update = await check();
      setUpdateStatus(update ? `Version ${update.version} is available — restart the app to see the install banner.` : "You're up to date.");
    } catch {
      setUpdateStatus("Couldn't check right now. Try again later.");
    }
  }

  return (
    <div className="settings">
      <header className="list-head">
        <div>
          <h1 className="list-title">Settings</h1>
        </div>
      </header>

      <section className="settings-group" aria-labelledby="removing-title">
        <h2 id="removing-title" className="settings-heading">
          Removing
        </h2>
        <label className="settings-row">
          <span className="settings-text">
            <span className="item-name">Always move to the Trash</span>
            <span className="item-meta">
              Even caches that rebuild themselves go to the Trash first, so every removal can be undone until you empty
              it. Uses the space until then.
            </span>
          </span>
          <input type="checkbox" checked={alwaysTrash} onChange={(event) => onAlwaysTrash(event.target.checked)} />
        </label>
      </section>

      <section className="settings-group" aria-labelledby="notifications-title">
        <h2 id="notifications-title" className="settings-heading">
          Notifications
        </h2>
        <MemoryWatchSwitch />
        {/* Without a licence this is an offer, not a switch: a checkbox would look free. */}
        {licence.licensed ? (
          <label className="settings-row">
            <span className="settings-text">
              <span className="item-name">Warn me when the disk is nearly full</span>
              <span className="item-meta">{LOW_DISK_WARNING}</span>
              {warningError && <span className="inline-error">{warningError}</span>}
            </span>
            <input type="checkbox" checked={warning} onChange={(event) => toggleWarning(event.target.checked)} />
          </label>
        ) : (
          <div className="settings-row">
            <span className="settings-text">
              <span className="item-name">A warning when the disk is nearly full</span>
              <span className="item-meta">{LOW_DISK_WARNING} Part of the full version.</span>
            </span>
            <button className="button button-quiet" onClick={onUnlock}>
              {GET_FULL_VERSION}
            </button>
          </div>
        )}
      </section>

      {exclusions.length > 0 && (
        <section className="settings-group" aria-labelledby="exclusions-title">
          <h2 id="exclusions-title" className="settings-heading">
            Never suggested
          </h2>
          {exclusions.map((path) => (
            <div key={path} className="settings-row">
              <span className="settings-text">
                <span className="item-meta path-text" title={path}>
                  {displayPath(path, home)}
                </span>
              </span>
              <button className="button button-quiet" onClick={() => onAllowAgain(path)}>
                Suggest again
              </button>
            </div>
          ))}
        </section>
      )}

      <section className="settings-group" aria-labelledby="access-title">
        <h2 id="access-title" className="settings-heading">
          Access
        </h2>
        <div className="settings-row">
          <span className="settings-text">
            <span className="item-name">
              {fullDiskAccess === false ? (
                <>
                  <Lock size={14} aria-hidden="true" /> Full Disk Access is off
                </>
              ) : (
                <>
                  <ShieldCheck size={14} aria-hidden="true" /> Full Disk Access is on
                </>
              )}
            </span>
            <span className="item-meta">
              Full Disk Access lets an app read the folders macOS keeps private, like Photos, Mail and Messages.
              StorageJanitor uses it only to measure how big they are. It never opens or uploads your files.
            </span>
          </span>
          {fullDiskAccess === false && (
            <button className="button button-quiet" onClick={onAllowAccess}>
              Allow access
            </button>
          )}
        </div>
      </section>

      <section className="settings-group" aria-labelledby="licence-title">
        <h2 id="licence-title" className="settings-heading">
          License
        </h2>
        <div className="settings-row">
          {licence.licensed ? (
            <>
              <span className="settings-text">
                <span className="item-name">Full version</span>
                <span className="item-meta">
                  License {licence.licenceId}, issued {licence.issued}.
                </span>
                {licenceError && <span className="inline-error">{licenceError}</span>}
              </span>
              <button
                className="button button-quiet"
                onClick={() =>
                  api
                    .removeLicence()
                    .then(onLicenceChanged)
                    .catch((removeFailure) => setLicenceError(String(removeFailure)))
                }
              >
                Remove license from this Mac
              </button>
            </>
          ) : (
            <>
              <span className="settings-text">
                <span className="item-name">Free version</span>
                <span className="item-meta">
                  {allowanceText(licence)} The full version is {FULL_PRICE} once, with no limit. Already have a key?
                  Enter it there too.
                </span>
              </span>
              <button className="button button-quiet" onClick={onUnlock}>
                {GET_FULL_VERSION}
              </button>
            </>
          )}
        </div>
      </section>

      <section className="settings-group" aria-labelledby="about-title">
        <h2 id="about-title" className="settings-heading">
          About
        </h2>
        <div className="settings-row">
          <span className="settings-text">
            <span className="item-name">StorageJanitor {version && `v${version}`}</span>
            <span className="item-meta">{updateStatus ?? "Updates install from inside the app."}</span>
          </span>
          <button className="button button-quiet" onClick={checkForUpdates}>
            Check for updates
          </button>
        </div>
        <div className="settings-row">
          <span className="settings-text">
            <span className="item-name">Removal history</span>
            <span className="item-meta path-text">{HISTORY_FILE}</span>
            {revealError && (
              <span className="inline-error" role="alert">
                {revealError}
              </span>
            )}
          </span>
          <button
            className="button button-quiet"
            onClick={() => {
              setRevealError(null);
              api
                .revealInFinder(HISTORY_FILE.replace(/^~/, home))
                .catch((revealFailure) =>
                  setRevealError(`${String(revealFailure)} The history file is created the first time you remove something.`),
                );
            }}
          >
            Show in Finder
          </button>
        </div>
      </section>
    </div>
  );
}
