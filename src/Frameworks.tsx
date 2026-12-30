import {publish} from "./notices";
import {checkRelease,labelFor} from "./releaseChecks";
import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {Puzzle,ChevronRight,ChevronDown,RefreshCw,Download,GitCompare,FolderOpen} from "lucide-react";

type Status={installed:string;verified:boolean;fingerprint:string;missing:string[];total:number;dependents:string[];vice:boolean;off:boolean};
export default function Frameworks({runner,compact,manage,updates,refreshInventory,refreshId=0}:{refreshInventory?:()=>Promise<void>;updates?:boolean;refreshId?:number;runner:string;compact?:boolean;manage?:()=>void}){
 const [status,set]=useState<Status>(),[working,busy]=useState(false),[report,show]=useState(""),[error,fail]=useState("");
 const [expanded,expand]=useState(false);
 const [notes,setNotes]=useState<{tag:string;body:string}>();
 const [latest,version]=useState(""),[available,offer]=useState(false);
 const [rechecked,stamp]=useState("");
 const [attempt,retry]=useState(0);
 const verifiedVersion=status?.verified?status.installed:status?.fingerprint&&localStorage.getItem("modvi.vise."+status.fingerprint);
 async function scan(verified=""){
 const data=await invoke<Status>("framework_status",{runner});
 if(data.fingerprint&&verified)localStorage.setItem("modvi.vise."+data.fingerprint,verified);
 const changed=status?.fingerprint!==data.fingerprint||status?.missing.join()!==data.missing.join()||status?.off!==data.off;
 stamp("Checked "+new Date().toLocaleTimeString()+" · "+(changed?"Status changed":"No change")+" · "+(data.total-data.missing.length)+" of "+data.total+" core files detected");
 set(data)
 }
 useEffect(()=>{let live=true;set(undefined);fail("");version("");setNotes(undefined);offer(false);
 invoke<Status>("framework_status",{runner}).then(v=>{if(live)set(v)}).catch(e=>{if(live)fail(String(e))});
 return()=>{live=false}},[runner,refreshId])
 useEffect(()=>{
   if(compact||!status)return;
   if(!refreshId&&!attempt&&localStorage.getItem("modvi.modChecks")==="off"){version("Recheck for releases");return}
   let live=true;
   offer(false);version("Checking release…");
   checkRelease("https://github.com/letilav0/VISE",verifiedVersion||"",false,!!(refreshId||attempt))
     .then(r=>{
       if(!live)return;
       setNotes({tag:r.tag_name,body:r.body?.trim()||"The publisher did not include notes for this release."});
       const bundle=r.assets.filter(a=>/^VISE-Runner-Bundle-[\w.-]+-windows-x64\.zip$/.test(a.name));
       publish(runner,"framework",verifiedVersion&&bundle.length===1&&r.relation==="newer"?[{id:r.tag_name,page:"Frameworks",title:"VISE "+r.tag_name+" available"}]:[]);
       offer(bundle.length===1&&r.relation==="newer");
       version(bundle.length!==1?"Review official bundle · "+r.tag_name:
         verifiedVersion&&r.relation==="newer"?labelFor(r):
         "Latest "+r.tag_name+(verifiedVersion?" · "+labelFor(r):""));
     }).catch(()=>{if(live)version("Latest version unavailable")});
   return()=>{live=false};
 },[status,verifiedVersion,compact,refreshId,attempt])
 async function action(kind:string){
 busy(true);if(kind!=="scan"){fail("");show("")}
 try{
 if(kind==="scan"){await scan();fail("");retry(n=>n+1)}
 else if(kind==="uninstall"){show(await invoke<string>("uninstall_vise",{runner}));await scan()}
 else if(kind==="copies"){show(await invoke<string>("review_vise_copies",{runner}))}
 else{
 const result=kind==="install"?await invoke<string>("install_vise",{runner}):await invoke<string>("dependency",{runner,kind:"vise",compare:kind==="verify"});
 show(result);
 const matches=result.includes("Core files verified")||(kind==="verify"&&result.split(" · Matches").length-1===status?.total);
 await scan(matches?result.split("\n")[0].split(" · ")[1]:"")
 }
 }catch(e){
   if(kind==="install"){show(String(e));await scan().catch(reason=>fail(String(reason)))}
   else fail(String(e))
 }finally{busy(false);if(["install","uninstall","scan"].includes(kind))await refreshInventory?.()}
 }
 const installed=status&&!status.missing.length;
 const label=!status?"Checking…":status.off?"Disabled proxy":installed?(verifiedVersion?"Verified "+verifiedVersion:"Core files present · version unknown"):status.missing.length===status.total?"Not detected":"Review files";
 const blocked=!status||working||status.off||(!installed&&(!!status.installed||status.missing.length!==status.total))||!!installed&&!available;
 const installButton=<button className="primary" disabled={blocked} onClick={()=>action("install")}>{installed?(available?"Update VISE":verifiedVersion?"Installed":"Compare first"):status?.installed?"Review files":"Install VISE"}</button>
 const feedback=<>{working&&<progress/>}{rechecked&&<p role="status">{rechecked}</p>}{report&&<p className="frameworkReport" role="status">{report}</p>}{error&&<p role="alert">{error}</p>}</>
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
   <div><small>Other ASI plugins</small><strong>{!status?"Unknown":status.dependents.join(", ")||"None detected"}</strong></div>
   <button aria-expanded={expanded} onClick={()=>expand(!expanded)}>
    <span><small>Core files</small><strong>{status?(status.total-status.missing.length)+" of "+status.total+" detected":"Check installation"}</strong></span><ChevronDown/>
   </button>
  </div>
  {expanded&&<div className="frameworkInfo">
   <div><FolderOpen/><code>{runner}</code></div>
   {status&&<p>{status.missing.length?"Missing files · "+status.missing.join(", "):"All expected core files are present."}</p>}
   <small>The official installer manages the runner’s proxy and settings. Other mods may also depend on VISE.</small>
  </div>}
  {notes&&<details key={notes.tag} className="frameworkNotes"><summary>Release notes · VISE {notes.tag}</summary>
   <article tabIndex={0}>{notes.body.split(/\r?\n/).map((line,i)=>/^#{1,6} /.test(line)?<h3 key={i}>{line.replace(/^#+ /,"")}</h3>:<div key={i}>{line||" "}</div>)}</article>
  </details>}
  <div className="frameworkActions">
   <button disabled={working} onClick={()=>action("verify")}><GitCompare/>Compare with latest</button>
   <button disabled={working} onClick={()=>action("download")}><Download/>Save bundle</button>
   <button disabled={working} onClick={()=>action("copies")}>Review duplicate installers</button>
   <button disabled={working} onClick={()=>action("scan")}><RefreshCw/>Recheck</button>
  </div>
  {refreshInventory&&installed&&<div className="frameworkInfo">
    <small>Clean start keeps VISE. Removing it separately can stop dependent mods from loading. Back up the runner first.</small>
    <button disabled={working||!status?.verified||status.off} onClick={()=>action("uninstall")}>Review VISE removal…</button>
  </div>}
  {feedback}
 </aside>
}

type TequilaStatus=Status&{blocked?:string;core:boolean;native:boolean;luau:boolean;vice:boolean;off:boolean};
export function TequilaFrameworks({runner,compact,manage}:{runner:string;compact?:boolean;manage?:()=>void}){
 const [working,busy]=useState(false),[report,show]=useState(""),[release,setRelease]=useState<{tag:string;body:string;newer:boolean}>();
 async function install(){
   busy(true);show("");
   try{show(await invoke<string>("install_vise",{runner}))}
   catch(e){show(String(e))}
   finally{busy(false);recheck(n=>n+1)}
 }
 const [status,set]=useState<TequilaStatus>(),[attempt,recheck]=useState(0),[error,fail]=useState(""),[stamp,checked]=useState("");
 useEffect(()=>{
   let live=true;
   set(undefined);fail("");checked("");
   invoke<TequilaStatus>("framework_status",{runner}).then(s=>{if(live){set(s);checked(new Date().toLocaleTimeString())}}).catch(e=>{if(live)fail(String(e))});
   return()=>{live=false}
 },[runner,attempt]);
 useEffect(()=>{
   setRelease(undefined);
   if(compact||!status||(!attempt&&localStorage.getItem("modvi.modChecks")==="off"))return;
   let live=true;
   checkRelease("https://github.com/letilav0/VISE",status.installed||"",false,!!attempt)
    .then(r=>{if(live)setRelease({tag:r.tag_name,body:r.body?.trim()||"No release notes provided.",newer:r.relation==="newer"})}).catch(()=>{});
   return()=>{live=false}
 },[status,attempt,compact]);
 const state=error?"Check failed":!status?"Checking…":status.off?"Proxy disabled":status.verified?"Verified "+status.installed:status.core?"Core detected":status.native?"Native only":"Not detected";
 if(compact)return <aside className="framework"><div className="frameworkRow"><Puzzle/><div><b>VISE</b><small>{state} · Tequila</small></div><button type="button" onClick={manage} aria-label="Check Tequila VISE"><ChevronRight/></button></div></aside>;
 const flag=(value?:boolean)=>!status?"Unknown":value?"Detected":"Not detected";
 return <aside className="frameworkCard">
   <div className="frameworkHead">
    <span className="workIcon"><Puzzle/></span>
    <div><div className="cardTitle"><h2>VISE</h2><small className="pill">{state}</small></div><p>Tequila · {runner}</p></div>
    <button className="primary" onClick={install} disabled={working||!status||!!status.blocked||status.off||(!status.verified&&status.missing.length!==status.total)||(status.verified&&!release?.newer)}>{working?"Preparing…":status?.verified?release?.newer?"Update VISE":"Installed":"Install VISE"}</button>
    <button disabled={working||(!status&&!error)} onClick={()=>recheck(n=>n+1)}><RefreshCw/>Recheck</button>
   </div>
   <div className="frameworkFacts">
    <div><small>Classic · vise_core.dll</small><strong>{flag(status?.core)}</strong></div>
    <div><small>Native · vise_core.dll</small><strong>{flag(status?.native)}</strong></div>
    <div><small>Luau · vise-luau.asi</small><strong>{flag(status?.luau)}</strong></div>
   </div>
   <p>ModVI runs the official VISE installer beside <b>tequila.exe</b> without the trainer. The separate native folder stays untouched. Close the game and back up the runner before approving.</p>
   {release&&<details><summary>VISE {release.tag} · Release notes</summary><p style={{whiteSpace:"pre-wrap",overflowWrap:"anywhere"}}>{release.body}</p></details>}
   {status?.blocked?<p role="alert">{status.blocked}</p>:status&&(status.off||(!status.verified&&status.missing.length!==status.total))&&<p>Review existing or disabled framework files before installing. ModVI cannot verify ownership.</p>}
   {report&&<p role="status" style={{whiteSpace:"pre-wrap",overflowWrap:"anywhere"}}>{report}</p>}
   {error?<p role="alert">{error}</p>:status&&<small role="status">Checked {stamp} · ViceHook DLL {status.vice?"present":"not detected"}. File checks cannot confirm activation.</small>}
 </aside>
}
