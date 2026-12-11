import { device, windowsPC, systemName } from "../platform";
import { useEffect, useState } from "react";
import { Check, Lock, ShieldCheck } from "lucide-react";
import { api } from "../api";
import { VerdictChip } from "../components/Verdict";

/**
 * First run: what the app does and promises, then straight to the scan. Full Disk Access
 * is asked for afterwards, from inside the app, once the scan shows how much it would add.
 */
export function Onboarding({
  onScan,
  startAtAccess = false,
  onCancel,
}: {
  onScan: () => void;
  startAtAccess?: boolean;
  /** Back to the app without rescanning (when opened from inside it). */
  onCancel?: () => void;
}) {
  const step = startAtAccess ? "access" : "welcome";
  const [access, setAccess] = useState<boolean | null>(null);

  useEffect(() => {
    if (step !== "access") return;
    let active = true;
    const check = async () => {
      const granted = await api.access();
      if (active) setAccess(granted);
    };
    check();
    const timer = setInterval(check, 1500);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, [step]);

  if (step === "welcome") {
    return (
      <main className="onboarding" data-tauri-drag-region>
        <div className="onboarding-card">
          <p className="wordmark">
            Storage<b>Janitor</b>
          </p>
          <h1 className="onboarding-title">See what's using your {device}'s storage.</h1>
          <p className="onboarding-lead">
            One scan finds what's taking space, explains each thing in plain English, and tells you
            whether it's safe to delete.
          </p>
          <ul className="promise-list">
            <li>
              <VerdictChip verdict="safe" />
              <span>only for things apps rebuild on their own, like caches.</span>
            </li>
            <li>
              <VerdictChip verdict="review" />
              <span>when you might want it: we explain what it is, you decide.</span>
            </li>
            <li>
              <VerdictChip verdict="keep" />
              <span>for your files and what {systemName} needs. {windowsPC ? "Windows manages these files." : "We never remove these, unless you uninstall the app they belong to."}</span>
            </li>
          </ul>
          <p className="onboarding-note">
            Nothing is removed without your OK. Your files and their names never leave your {device}.
          </p>
          <p className="onboarding-note">
            {windowsPC ? "The scan measures your Windows system drive with your account’s permissions. Protected folders and online-only files are skipped." : <>During the scan, macOS may ask whether StorageJanitor can look in folders such as Documents and Downloads.
            Allow each one so it can be measured.</>}
          </p>
          <button className="button button-primary button-large" onClick={onScan}>
            Scan my {device}
          </button>
        </div>
      </main>
    );
  }

  return (
    <main className="onboarding" data-tauri-drag-region>
      <div className="onboarding-card">
        <span className={`access-badge${access ? " granted" : ""}`}>
          {access ? <ShieldCheck size={18} /> : <Lock size={18} />}
          {access ? "Full Disk Access is on" : "Full Disk Access is off"}
        </span>
        <h1 className="onboarding-title">Let StorageJanitor measure the folders macOS keeps private.</h1>
        <p className="onboarding-lead">
          macOS hides some folders — like Photos, Mail and Messages — from every app until you allow
          it. Until then those folders show up as “Not checked yet”.
        </p>
        <ol className="access-steps">
          <li>Open System Settings with the button below.</li>
          <li>
            Turn on <b>StorageJanitor</b> under Full Disk Access.
          </li>
          <li>Come back here — this page notices on its own.</li>
        </ol>
        <p className="access-note">
          Full Disk Access lets an app read those folders. StorageJanitor uses it only to measure how big they
          are. It never opens or uploads your files, and nothing is removed without your OK. If the switch is on
          but this page still says off, quit and reopen StorageJanitor.
        </p>
        <div className="onboarding-actions">
          {access ? (
            <button className="button button-primary button-large" onClick={onScan} >
              <Check size={18} /> Scan my {device}
            </button>
          ) : (
            <>
              <button className="button button-primary button-large" onClick={() => api.openAccessSettings()} >
                Open System Settings
              </button>
              {onCancel && (
                <button className="button button-quiet button-large" onClick={onCancel}>
                  Not now
                </button>
              )}
            </>
          )}
        </div>
      </div>
    </main>
  );
}
