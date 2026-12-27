import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {Puzzle,ChevronRight,RefreshCw} from "lucide-react";

type Status={fingerprint:string;missing:string[];total:number;editor:boolean;vice:boolean;off:boolean};
export default function Frameworks({runner,compact,manage}:{runner:string;compact?:boolean;manage?:()=>void}){
 const [status,set]=useState<Status>(),[working,busy]=useState(false),[report,show]=useState(""),[error,fail]=useState("");
 const [latest,version]=useState("");
 async function scan(verified=""){
 const data=await invoke<Status>("framework_status",{runner});
 if(data.fingerprint&&verified)localStorage.setItem("modvi.vise."+data.fingerprint,verified);
 set(data)
 }
 useEffect(()=>{let live=true;set(undefined);fail("");version("");
 invoke<Status>("framework_status",{runner}).then(v=>{if(live)set(v)}).catch(e=>{if(live)fail(String(e))});
 if(!compact)invoke<{tag_name:string}>("github_release",{link:"https://github.com/letilav0/VISE"}).then(r=>{if(live)version(r.tag_name)}).catch(()=>{if(live)version("unavailable")});
 return()=>{live=false}},[runner,compact])
 async function action(kind:string){
 busy(true);fail("");show("");
 try{
 if(kind==="scan")await scan();
 else{
 const result=kind==="install"?await invoke<string>("install_vise",{runner}):await invoke<string>("dependency",{runner,kind:"vise",compare:kind==="verify"});
 show(result);
 const matches=result.includes("Core files verified")||(kind==="verify"&&result.split(" · Matches").length-1===status?.total);
 await scan(matches?result.split("\n")[0].split(" · ")[1]:"")
 }
 }catch(e){fail(String(e))}finally{busy(false)}
 }
 const installed=status&&!status.missing.length;
 const verifiedVersion=status?.fingerprint&&localStorage.getItem("modvi.vise."+status.fingerprint);
 const label=!status?"Checking…":status.off?"Disabled proxy":installed?(verifiedVersion?"Verified "+verifiedVersion:"Core files present · version unknown"):status.missing.length===status.total?"Not detected":"Review files";
 return <aside className="framework"><div className="frameworkRow"><Puzzle/><div><b>VISE</b><small>{label}{latest&&" · Latest "+latest}</small></div>
 {(!compact||!installed)&&<button className="primary" disabled={!status||working||status.off} onClick={()=>action("install")}>{installed?"Update / repair":"Install VISE"}</button>}
 {manage&&<button onClick={manage} disabled={working} title="Manage frameworks" aria-label="Manage frameworks"><ChevronRight/></button>}</div>
 {!compact&&<>
 <p>Shared loader for compatible ASI and Luau mods. The official installer manages the runner’s proxy and settings.</p>
 <code>{runner}</code>
 {status&&status.missing.length>0&&<p>Missing · {status.missing.join(", ")}</p>}
 {status?.off&&<p>Review the disabled proxy in your launcher before installing.</p>}
 <div className="actions"><button disabled={working} onClick={()=>action("verify")}>Compare with latest</button><button disabled={working} onClick={()=>action("download")}>Save bundle</button><button disabled={working} onClick={()=>action("scan")}><RefreshCw/> Recheck</button></div>
 <h4>Bundled capabilities</h4><p>ViceHook and ScriptHook VI compatibility · {status?.vice?"ViceHook.dll detected":"ViceHook.dll not detected"}</p>
 <h4>Known dependents</h4><p>{status?.editor?"Modmee Character Editor detected":"None detected"} · Other plugins may also depend on VISE.</p></>}
 {working&&<progress/>}{report&&<p role="status" style={{whiteSpace:"pre-wrap"}}>{report}</p>}{error&&<p role="alert">{error}</p>}
 </aside>
}
