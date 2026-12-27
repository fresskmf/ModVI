import {checkRelease,labelFor} from "./releaseChecks";
import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {Puzzle,ChevronRight,ChevronDown,RefreshCw,Download,GitCompare,FolderOpen} from "lucide-react";

type Status={fingerprint:string;missing:string[];total:number;dependents:string[];vice:boolean;off:boolean};
export default function Frameworks({runner,compact,manage,updates,refreshId=0}:{updates?:boolean;refreshId?:number;runner:string;compact?:boolean;manage?:()=>void}){
 const [status,set]=useState<Status>(),[working,busy]=useState(false),[report,show]=useState(""),[error,fail]=useState("");
 const [expanded,expand]=useState(false);
 const [latest,version]=useState("");
 const [attempt,retry]=useState(0);
 const verifiedVersion=status?.fingerprint&&localStorage.getItem("modvi.vise."+status.fingerprint);
 async function scan(verified=""){
 const data=await invoke<Status>("framework_status",{runner});
 if(data.fingerprint&&verified)localStorage.setItem("modvi.vise."+data.fingerprint,verified);
 set(data)
 }
 useEffect(()=>{let live=true;set(undefined);fail("");version("");
 invoke<Status>("framework_status",{runner}).then(v=>{if(live)set(v)}).catch(e=>{if(live)fail(String(e))});
 return()=>{live=false}},[runner,refreshId])
 useEffect(()=>{
   if(compact||!status)return;
   let live=true;
   version("Checking release…");
   checkRelease("https://github.com/letilav0/VISE",verifiedVersion||"",false,!!(refreshId||attempt))
     .then(r=>{
       if(!live)return;
       const bundle=r.assets.filter(a=>/^VISE-Runner-Bundle-[\w.-]+-windows-x64\.zip$/.test(a.name));
       version(bundle.length!==1?"Review official bundle · "+r.tag_name:
         verifiedVersion&&r.relation==="newer"?labelFor(r):
         "Latest "+r.tag_name+(verifiedVersion?" · "+labelFor(r):""));
     }).catch(()=>{if(live)version("Latest version unavailable")});
   return()=>{live=false};
 },[status,verifiedVersion,compact,refreshId,attempt])
 async function action(kind:string){
 busy(true);fail("");show("");
 try{
 if(kind==="scan"){await scan();retry(n=>n+1)}
 else{
 const result=kind==="install"?await invoke<string>("install_vise",{runner}):await invoke<string>("dependency",{runner,kind:"vise",compare:kind==="verify"});
 show(result);
 const matches=result.includes("Core files verified")||(kind==="verify"&&result.split(" · Matches").length-1===status?.total);
 await scan(matches?result.split("\n")[0].split(" · ")[1]:"")
 }
 }catch(e){fail(String(e))}finally{busy(false)}
 }
 const installed=status&&!status.missing.length;
 const label=!status?"Checking…":status.off?"Disabled proxy":installed?(verifiedVersion?"Verified "+verifiedVersion:"Core files present · version unknown"):status.missing.length===status.total?"Not detected":"Review files";
 const installButton=<button className="primary" disabled={!status||working||status.off} onClick={()=>action("install")}>{installed?"Update / repair":"Install VISE"}</button>
 const feedback=<>{working&&<progress/>}{report&&<p className="frameworkReport" role="status">{report}</p>}{error&&<p role="alert">{error}</p>}</>
 if(compact)return <aside className="framework"><div className="frameworkRow"><Puzzle/><div><b>VISE</b><small>{label}</small></div>
  {!installed&&installButton}
  {manage&&<button onClick={manage} disabled={working} title="Manage frameworks" aria-label="Manage frameworks"><ChevronRight/></button>}
 </div>{feedback}</aside>
 const partial=status&&status.missing.length>0&&status.missing.length<status.total;
 return <aside className="frameworkCard">
  <div className="frameworkHead">
   <span className="workIcon"><Puzzle/></span>
   <div><div className="cardTitle"><h2>VISE</h2>
    <small className={"pill stateBadge "+(status?.off||partial?"attention":installed?"ok":"")}>{error&&!status?"Unavailable":label}</small>
    {latest&&<small>{latest}</small>}
   </div><p>{updates?"Framework · Managed separately by the official installer.":"Shared loader for ASI plugins and Luau scripts."}</p></div>
   {installButton}
  </div>
  {!!status?.dependents.length&&(!installed||status.off)&&<p className="warn">ASI plugins were detected. They may need VISE. Check the core files and proxy before playing.</p>}
  {installed&&!verifiedVersion&&<p>Compare with latest to verify the installed files before deciding whether to update.</p>}
  {status?.off&&<p className="warn">Review the disabled proxy in your launcher before installing.</p>}
  <div className="frameworkFacts">
   <div><small>Included compatibility</small><strong>ViceHook &amp; ScriptHook VI</strong></div>
   <div><small>Detected ASI plugins</small><strong>{!status?"Unknown":status.dependents.join(", ")||"None detected"}</strong></div>
   <button aria-expanded={expanded} onClick={()=>expand(!expanded)}>
    <span><small>Core files</small><strong>{status?(status.total-status.missing.length)+" of "+status.total+" detected":"Check installation"}</strong></span><ChevronDown/>
   </button>
  </div>
  {expanded&&<div className="frameworkInfo">
   <div><FolderOpen/><code>{runner}</code></div>
   {status&&<p>{status.missing.length?"Missing files · "+status.missing.join(", "):"All expected core files are present."}</p>}
   <small>The official installer manages the runner’s proxy and settings. Other mods may also depend on VISE.</small>
  </div>}
  <div className="frameworkActions">
   <button disabled={working} onClick={()=>action("verify")}><GitCompare/>Compare with latest</button>
   <button disabled={working} onClick={()=>action("download")}><Download/>Save bundle</button>
   <button disabled={working} onClick={()=>action("scan")}><RefreshCw/>Recheck</button>
  </div>
  {feedback}
 </aside>
}
