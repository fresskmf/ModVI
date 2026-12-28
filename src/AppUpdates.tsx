import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { RefreshCw, Download } from "lucide-react";
import {publish,read} from "./notices";
import metadata from "../package.json";
import "./AppUpdates.css";

type Release = { version: string | null; notes: string | null; trusted: boolean };
const day = 86400000;
const stamp = "modvi.appUpdate.success";

export function useAppUpdates() {
  const [auto, setAuto] = useState(localStorage.getItem("modvi.auto") !== "off");
  const [last, setLast] = useState(Number(localStorage.getItem(stamp)));
  const [release, setRelease] = useState<Release>();
  const [error, setError] = useState("");
  const [hidden, setHidden] = useState(localStorage.getItem("modvi.dismissed"));
  const [busy, setBusy] = useState("");
  const lock = useRef(false);

  async function request(download = false) {
    if (lock.current || !isTauri()) return;
    lock.current = true;
    setBusy(download ? "Downloading and verifying…" : "Checking…");
    setError("");
    try {
      if (download) {
        await invoke("download_app_update", { version: release?.version });
      } else {
        const data = await invoke<Release>("app_update_status");
        setRelease(data);
        const now = Date.now();
        localStorage.setItem(stamp, String(now));
        setLast(now);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      lock.current = false;
      setBusy("");
    }
  }

  useEffect(() => {
    if (!auto) return;
    void request();
    const timer = window.setInterval(() => void request(), day);
    return () => window.clearInterval(timer);
  }, [auto]);

  const version = release?.version;
  const pending = !!version && version !== hidden;
  useEffect(()=>{
    if(release)publish("app","app",pending?[{id:version!,title:"ModVI "+version+" available",page:"Updates"}]:[]);
    else if(read("app").some(n=>n.id===metadata.version))publish("app","app",[]);
  },[release,pending,version]);
  const panel = <section className="packages appUpdates">
    <aside className="frameworkCard">
      <div className="frameworkHead">
        <span className="workIcon"><Download/></span>
        <div><div className="cardTitle"><h2>ModVI</h2><small className="pill">v{metadata.version.replace("+",".")}</small></div>
          <p aria-live="polite">{busy || (error ? "Update status unavailable" : version ? "Version " + version + " available" : release ? "Up to date" : "Stable releases")}</p>
        </div>
        <button disabled={!!busy || !isTauri()} onClick={() => void request()}><RefreshCw/> Check now</button>
      </div>
      {error && <p role="alert">{error}</p>}
      {version && !error && <>
        {release.notes && <div className="appNotes">{release.notes}</div>}
        <div className="frameworkActions">
          {release.trusted ? <button className="primary" disabled={!!busy} onClick={() => void request(true)}>Download v{version}</button>
            : <span>This preview has no trusted updater key. Install a signed release manually.</span>}
          <button disabled={!!busy} onClick={() => {
            localStorage.setItem("modvi.dismissed", pending ? version : "");
            setHidden(pending ? version : "");
          }}>{pending ? "Dismiss notification" : "Show notification"}</button>
        </div>
        {release.trusted && <p>Windows setup requires a second confirmation after verification.</p>}
      </>}
      <div className="appSchedule">
        <label><input type="checkbox" checked={auto} onChange={e => {
          localStorage.setItem("modvi.auto", e.target.checked ? "on" : "off");
          setAuto(e.target.checked);
        }}/> Check on startup and daily</label>
        <small>{last ? "Last successful check · " + new Date(last).toLocaleString() : "No successful checks yet"}</small>
      </div>
    </aside>
  </section>;
  return { panel, pending, available:!!version&&!error, auto, schedule:(value:boolean)=>{
    localStorage.setItem("modvi.auto",value?"on":"off");setAuto(value);
  }};
}
