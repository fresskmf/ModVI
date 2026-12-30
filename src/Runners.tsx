import {useEffect,useState} from "react";
import {invoke,isTauri} from "@tauri-apps/api/core";
import {Check,ChevronDown,FolderPlus,Gamepad2,RefreshCw,X} from "lucide-react";
import "./Runners.css";

type Report={path:string;identity:string;name:string;mode:string;exe:string;stamp:string;folders:string[];signals:string[]};
export type Saved=Report & {alias?:string;offline?:boolean;changed?:boolean;review?:boolean};
const key="modvi.runners.v1";
const read=(path:string)=>invoke<Report>("inspect_runner",{path});
function stored():Saved[]{
 try{const list=JSON.parse(localStorage.getItem(key)||"[]");return Array.isArray(list)?list.filter(r=>typeof r?.path==="string"):[]}catch{return []}
}
const title=(r:Saved)=>r.alias||r.name;

export function useRunners(path:string,switchTo:(p:string,inventory:boolean)=>void){
 const [saved,set]=useState<Saved[]>(stored);
 const [found,discover]=useState<Report[]>([]);
 const [open,show]=useState(false),[working,work]=useState(false),[error,fail]=useState("");
 const [validated,validate]=useState("");
 const active=saved.find(r=>r.path===path);
 const locked=!!path&&(validated!==path||!active||active.offline||active.review||active.mode==="Inventory only");
 function save(list:Saved[]){localStorage.setItem(key,JSON.stringify(list));set(list)}
 async function scan(){
   if(!isTauri())return;
   work(true);fail("");
   try{
     const list=stored();
     if(path&&!list.some(r=>r.path===path))list.push({path,name:"Runner",identity:path,exe:"",mode:"Inventory only",signals:[],folders:[],stamp:""});
     const refreshed=await Promise.all(list.map(async r=>{
       try{const next=await read(r.path);return {...next,alias:r.alias,review:r.review||!!r.stamp&&(r.mode!==next.mode||r.name!==next.name||r.identity!==next.identity),changed:!!r.stamp&&(r.stamp!==next.stamp||r.mode!==next.mode||r.name!==next.name)}}
       catch{return {...r,offline:true}}
     }));
     save(refreshed);validate(path);
     discover(await invoke<Report[]>("discover_runners"));
   }catch(e){fail(String(e))}finally{work(false)}
 }
 useEffect(()=>{void scan()},[]);
 async function activate(r:Saved){
   work(true);fail("");
   try{
     const next=await read(r.path);
     if(r.identity!==next.identity||r.name!==next.name||r.mode!==next.mode){await scan();fail("Installation changed. Review the new detection before switching.");return}
     const list=saved.filter(x=>x.identity!==next.identity&&x.path!==next.path);
     save([...list,{...next,alias:r.alias}]);validate(next.path);switchTo(next.path,next.mode==='Inventory only');show(false);
   }catch(e){fail(String(e))}finally{work(false)}
 }
 async function inspect(path:string){
   show(true);work(true);fail("");
   try{const r=await read(path.replace(/[\\/][^\\/]+\.exe$/i,""));discover(old=>[r,...old.filter(x=>x.identity!==r.identity)]);
     if(saved.some(x=>x.identity===r.identity))fail("Already registered. Choose Switch to use this installation.");
   }catch(e){fail(String(e))}finally{work(false)}
 }
 async function browse(){
   fail("");
   try{const p=await invoke<string|null>("choose_folder",{library:false});if(p)await inspect(p)}catch(e){fail(String(e))}
 }
 function change(r:Saved,alias?:string){save(alias===undefined?saved.filter(x=>x.path!==r.path):saved.map(x=>x.path===r.path?{...r,alias:alias.trim()}:x))}
 const candidates=found.filter(f=>!saved.some(s=>s.identity===f.identity));
 const label=active?title(active):path?"Checking runner…":"Add runner";
 const dialog=open&&<dialog className="runnerDialog" aria-label="Runner installations" ref={el=>{if(el&&!el.open)el.showModal()}} onClose={()=>show(false)}>
   <div className="line"><h2>Runner installations</h2><button aria-label="Close runners" onClick={()=>show(false)}><X/></button></div>
   <p>Drop a runner folder or executable here to inspect it. Switching leaves files in place.</p>
   <div className="actions"><button className="primary" disabled={working} onClick={browse}><FolderPlus/>Choose installation folder</button><button disabled={working} onClick={scan}><RefreshCw/>Scan again</button></div>
   {error&&<p role="alert">{error}</p>}
   {saved.length>0&&<h3>Registered</h3>}
   {saved.map(r=><Row key={r.path} r={r} active={r.path===path} change={change} select={activate} disabled={working}/>)}
   <h3>Discovered</h3>
   {candidates.map(r=><Row key={r.identity} r={r} select={activate} disabled={working}/>)}
   {!candidates.length&&<p>{working?"Checking installations…":"No new installations in known AppData locations or Windows installation records. Choose a folder for portable or custom runners."}</p>}
 </dialog>;
 async function detected(p:string){try{const r=await read(p);if(r.name==='VODKA'&&r.mode==='Managed')await activate(r);else await inspect(p)}catch(e){fail(String(e));show(true)}}
 const button=<button className="runnerSwitch" disabled={working} onClick={()=>show(true)} aria-label="Switch runner" title={path||"Add runner"}><Gamepad2/><strong>{label}</strong><ChevronDown/></button>;
 return {saved,button,dialog,active,locked,ready:!path||validated===path,label,show,inspect,detected,count:candidates.length,open};
}

function Row({r,active,change,select,disabled}:{r:Saved;active?:boolean;change?:(r:Saved,alias?:string)=>void;select:(r:Saved)=>void;disabled:boolean}){
 const [alias,rename]=useState(r.alias||""),[link,input]=useState(""),[notes,set]=useState("");
 async function review(){
   set("Reading public README…");
   try{const hints=await invoke<string[]>("runner_readme",{link});set(hints.join(" · ")||"No known folder or loader references.")}
   catch(e){set(String(e))}
 }
 return <article className="runnerRow">
   <div className="line"><div><strong>{title(r)}</strong><small>{r.offline?"Location unavailable":r.name==="Tequila"?"Library transfers":r.mode}{r.changed?" · Installation changed":""}</small></div>
   {active&&!r.review?<b><Check/> Active</b>:<button disabled={disabled||r.offline} onClick={()=>select(r)}>{r.review?"Accept change":change?"Switch":"Add runner"}</button>}</div>
   <code>{r.path}</code>
   {r.review&&<p>Runner identity or support changed. Review before accepting.</p>}{r.offline?<p>Reconnect the original location to recover its history. Adding another path creates a separate record.</p>:<>
   <p>{r.exe} · {r.folders.length?r.folders.join(" · "):"No standard mod folders detected"}</p>
   {r.mode==="Inventory only"&&<p>{r.name==="Tequila"?"Install eligible saved mods from All runners. Manage VISE in Tequila.":"File listing only. Manage changes in the launcher."}</p>}</>}
   <details><summary>Detection details{change?" and preferences":""}</summary>
    <p>{r.name} · {r.signals.join(" · ")||"No additional signals"}</p>
    {change&&<div className="actions"><input aria-label="Installation nickname" placeholder={r.name} value={alias} maxLength={48} onChange={e=>rename(e.target.value)}/><button disabled={disabled} onClick={()=>change(r,alias)}>Save name</button>{!active&&<button disabled={disabled} onClick={()=>change(r)}>Forget shortcut</button>}</div>}
    <p>Optional GitHub README hints never enable file changes.</p>
    <div className="actions"><input aria-label="Runner repository" placeholder="https://github.com/owner/repo" value={link} onChange={e=>input(e.target.value)}/><button disabled={!link.trim()} onClick={review}>Check README</button></div>
    <p>{notes}</p>
   </details>
 </article>
}
