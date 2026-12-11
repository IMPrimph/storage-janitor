import { windowsPC, device } from "../platform";
import { useEffect, useState } from "react";
import { api, type MemoryHistory, type MemoryNow, type MemoryRestart, type MemoryWatch } from "../api";
import { formatBytes, formatDateTime } from "../format";

const MEMORY_WATCH_TEXT =
  `Checks memory every few seconds in the background, without keeping StorageJanitor open, and warns you when an app grows fast or memory runs low. It also keeps a few days of app names and sizes on this ${device}, so a freeze can be explained afterwards. Nothing leaves your ${device}, and it never quits anything by itself.`;

const REFRESH_MILLISECONDS = 5000;
const PRESSURE_LOW = 2;
const PRESSURE_CRITICAL = 4;

function statusOf(pressure: number): { title: string; detail: string; tone: string } {
  if (pressure >= PRESSURE_CRITICAL) {
    return { title: "Memory is critically low", detail: `Your ${device} may freeze soon. Save your work and quit what you can.`, tone: "critical" };
  }
  if (pressure >= PRESSURE_LOW) {
    return { title: "Memory is running low", detail: `Quit what you don't need to keep your ${device} responsive.`, tone: "low" };
  }
  return { title: "Memory is fine", detail: `Your ${device} has room for what's running.`, tone: "" };
}

/** The switch, on this screen and in Settings. It shows what macOS says, not just what was asked for. */
export function MemoryWatchSwitch() {
  const [watch, setWatch] = useState<MemoryWatch | null>(null);
  const [changing, setChanging] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const read = () =>
      api
        .memoryWatch()
        .then((status) => active && setWatch(status))
        .catch(() => undefined);
    read();
    const timer = setInterval(read, REFRESH_MILLISECONDS);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, []);

  async function toggle(enabled: boolean) {
    setChanging(true);
    setError(null);
    try {
      setWatch(await api.setMemoryWatch(enabled));
    } catch (toggleFailure) {
      setError(String(toggleFailure));
      setWatch(await api.memoryWatch().catch(() => watch));
    } finally {
      setChanging(false);
    }
  }

  const stopped = watch?.enabled === true && !watch.running;
  return (
    <label className="settings-row">
      <span className="settings-text">
        <span className="item-name">Warn me before my {device} runs out of memory</span>
        <span className="item-meta">{MEMORY_WATCH_TEXT}</span>
        {(error || stopped) && (
          <span className="inline-error" role="alert">
            {error ?? "Memory watch has stopped, so you won't get warnings. Turn it off and on again."}
          </span>
        )}
      </span>
      <input type="checkbox" checked={watch?.enabled === true} disabled={watch === null || changing} onChange={(event) => toggle(event.target.checked)} />
    </label>
  );
}

const whenOf = (unixSeconds: number) => formatDateTime(new Date(unixSeconds * 1000).toISOString());

/** What the Mac's memory is doing now, and what the background watch recorded. */
export function MemoryScreen() {
  const [now, setNow] = useState<MemoryNow | null>(null);
  const [history, setHistory] = useState<MemoryHistory | null>(null);
  const [quitting, setQuitting] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const read = () =>
      api
        .memoryNow()
        .then((reading) => active && setNow(reading))
        .catch(() => active && setError("Couldn't read memory right now."));
    read();
    const timer = setInterval(read, REFRESH_MILLISECONDS);
    api
      .memoryHistory()
      .then((recorded) => active && setHistory(recorded))
      .catch(() => undefined);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, []);

  async function quit(name: string) {
    setQuitting(name);
    setError(null);
    try {
      await api.quitApp(name);
      setNow(await api.memoryNow());
    } catch (quitFailure) {
      setError(String(quitFailure));
    } finally {
      setQuitting(null);
    }
  }

  if (!now) return <p className="empty-note">{error ?? "Reading memory…"}</p>;
  const status = statusOf(now.pressure);

  return (
    <div className="memory">
      <header>
        <div className="memory-status">
          <h1 className={`list-title ${status.tone}`}>{status.title}</h1>
        </div>
        <p className="list-description" role="status">
          {status.detail}
          {windowsPC ? ` ${now.freePercent}% of physical memory is available.` : now.swapUsed > 0 && ` macOS has moved ${formatBytes(now.swapUsed)} of memory to disk.`}
        </p>
      </header>

      <section className="settings-group" aria-label="Memory watch">
        <MemoryWatchSwitch />
      </section>

      {error && (
        <p className="inline-error" role="alert">
          {error}
        </p>
      )}

      <section aria-labelledby="memory-apps-title">
        <h2 id="memory-apps-title" className="section-title">
          Using the most now
        </h2>
        <p className="section-note">{windowsPC ? "Processes with the same executable name are grouped. Open Task Manager for individual processes." : <>Each app counts with all its helpers, so every Chrome tab is part of Google Chrome. In Chrome, Window ▸ Task Manager shows which tab.</>}</p>
        <ul className="memory-apps">
          {now.apps.map((app) => (
            <li key={app.name}>
              <span className="item-text">
                <span className="item-name">{app.name}</span>
              </span>
              <span className="size-cell">{formatBytes(app.bytes)}</span>
              {app.canQuit && (
                <button className="button button-quiet" disabled={quitting !== null} onClick={() => quit(app.name)}>
                  {quitting === app.name ? "Quitting…" : "Quit"}
                </button>
              )}
            </li>
          ))}
        </ul>
      </section>

      {history && history.alerts.length > 0 && (
        <section aria-labelledby="memory-alerts-title">
          <h2 id="memory-alerts-title" className="section-title">
            Recent warnings
          </h2>
          <ul className="memory-alerts">
            {history.alerts.map(([time, text]) => (
              <li key={time}>
                <span className="item-text">
                  <span className="item-name">{text}</span>
                  <span className="item-meta">{whenOf(time)}</span>
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {history && history.restarts.length > 0 && (
        <section aria-labelledby="memory-restarts-title">
          <h2 id="memory-restarts-title" className="section-title">
            Before your last restarts
          </h2>
          {history.restarts.map((restart) => (
            <RestartRecord key={restart.time} restart={restart} />
          ))}
        </section>
      )}

      {history && history.restarts.length === 0 && (
        <p className="empty-note">With the warning on, if your {device} freezes and you have to restart it, this screen will show what was growing just before.</p>
      )}
    </div>
  );
}

function RestartRecord({ restart }: { restart: MemoryRestart }) {
  const short = restart.pressure >= PRESSURE_LOW;
  return (
    <article className="memory-restart">
      <h3 className="memory-restart-title">{whenOf(restart.time)}</h3>
      <p className="memory-restart-note">
        {short
          ? `Memory was ${restart.pressure >= PRESSURE_CRITICAL ? "critically low" : "running low"}, with ${formatBytes(restart.swapUsed)} moved to disk. This may be why your ${device} froze.`
          : "Memory looked fine, so this restart probably wasn't a memory problem."}
      </p>
      <ul className="memory-restart-apps">
        {restart.apps.map((app) => (
          <li key={app.name}>
            <span className="item-text">
              <span className="item-name">{app.name}</span>
              {app.grew !== null && app.grew >= 1_000_000_000 && <span className="item-meta">Grew {formatBytes(app.grew)} in the last few minutes</span>}
            </span>
            <span className="size-cell">{formatBytes(app.bytes)}</span>
          </li>
        ))}
      </ul>
    </article>
  );
}
