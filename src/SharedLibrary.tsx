import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {Box,ChevronDown,RefreshCw,Search,X} from "lucide-react";
import type {Saved} from "./Runners";
import "./SharedLibrary.css";

type Mod={path:string;id:string;name:string;group:string;version:string;source:string;files:string[];status:string;copy:boolean};
type Snapshot={rows:Mod[];errors:{path:string;message:string;recovery?:boolean}[];matches:{path:string;group:string}[]};
type Plan={token:string;name:string;version:string;source:string;files:string[]};
type Request={from:string;target:string;id:string;remove:boolean};
type Props={revision:number;filter:string;library:string;runners:Saved[];current:string;manage:()=>void;open:(id:string)=>void;refresh:()=>Promise<void>};
const label=(r:Saved)=>r.alias||r.name;
const available=(r:Saved)=>!r.offline&&!r.review&&(r.mode!=="Inventory only"||r.name==="Tequila");
export default function SharedLibrary({revision,filter,library,runners,current,manage,open,refresh}:Props){
 const [data,set]=useState<Snapshot>({rows:[],errors:[],matches:[]});
 const [query,search]=useState(""),[expanded,expand]=useState(""),[error,fail]=useState(""),[notice,say]=useState("");
 const [busy,wait]=useState(false),[serial,rescan]=useState(0);
 const [plan,review]=useState<{request:Request;details:Plan}>(),[ok,approve]=useState(false);
 const [picks,pick]=useState<Record<string,number>>({});
 const paths=runners.filter(r=>!r.offline&&!r.review).map(r=>r.path);
 const key=JSON.stringify(paths);
 const name=(p:string)=>{const r=runners.find(r=>r.path===p);return r?label(r):p};
 const call=<T,>(action:string,arg:unknown)=>invoke<T>("shared_library",{action,library,paths,arg});
 useEffect(()=>{
   let live=true;
   wait(true);fail("");review(undefined);pick({});
   call<Snapshot>("list",null).then(d=>{if(live)set(d)}).catch(e=>{if(live){fail(String(e));set({rows:[],errors:[],matches:[]})}}).finally(()=>{if(live)wait(false)});
   return()=>{live=false}
 },[library,key,serial,revision]);
 const groups=new Map<string,Mod[]>();
 for(const row of data.rows){if(filter&&row.path!==filter)continue;const list=groups.get(row.group)||[];list.push(row);groups.set(row.group,list)}
 const shown=[...groups.entries()].filter(([,mods])=>mods.some(m=>[m.name,m.source,name(m.path)].join(" ").toLowerCase().includes(query.toLowerCase()))).sort((a,b)=>a[1][0].name.localeCompare(b[1][0].name));
 async function preview(m:Mod,r:Saved,remove=false){
   const request={from:m.path,id:m.id,target:r.path,remove};
   wait(true);say("");fail("");approve(false);
   try{review({request,details:await call<Plan>("preview",request)})}
   catch(e){fail(label(r)+" · "+String(e))}finally{wait(false)}
 }
 async function run(target:string,recover=false){
   if(!recover&&(!plan||!ok))return;
   wait(true);fail("");
   try{
     if(recover&&!await invoke<boolean>("approve",{question:"Recover the interrupted change on "+name(target)+"? Close the game and launcher first."}))return;
     await call(recover?"recover":"apply",recover?{target}:{...plan!.request,token:plan!.details.token});
     say(name(target)+" · "+(recover?"Recovered":plan!.details.name+(plan!.request.remove?" removed":" installed. Verify loading in the launcher.")));
     if(target===current)await refresh();
   }catch(e){fail(String(e));return}
   finally{review(undefined);wait(false)}
   rescan(n=>n+1);
 }
 return <section className="packages sharedLibrary">
   <div className="line"><h1>Library</h1><div className="push"/><button onClick={manage}>{runners.length} runners</button><button aria-label="Refresh library" disabled={busy} onClick={()=>rescan(n=>n+1)}><RefreshCw/></button></div>
   <div className="sharedTools"><span>{groups.size} managed {groups.size===1?"mod":"mods"} · Select a mod to compare installations</span><label><Search/><input type="search" placeholder="Find a mod or runner" value={query} onChange={e=>search(e.target.value)}/></label></div>
   {notice&&<p role="status">{notice}</p>}
   {data.errors.map(e=><aside key={e.path} className="workCard">{name(e.path)} · {e.message} {e.recovery&&<button disabled={busy} onClick={()=>run(e.path,true)}>Recover</button>}</aside>)}
   {busy&&<progress/>}
   {!shown.length&&!busy&&<p>{query?"No matching mods.":filter?"No ModVI packages installed on "+name(filter)+". Choose All runners to copy a saved mod, or open Inventory for external files.":"No saved mods found for these installations. Open a managed runner’s Library to import existing records."}</p>}
   {shown.map(([group,mods])=>{
     const m=mods[picks[group]||0]||mods[0],active=expanded===group;
     return <article className="sharedCard" key={group}>
       <button className="sharedTitle" disabled={busy} aria-expanded={active} onClick={()=>{expand(active?"":group);fail("");say("")}}>
         <Box/><strong>{m.name}</strong><span className="sharedBadges">{mods.map(v=><small key={v.path+v.id} data-ok={v.status==="Installed"}>{name(v.path)} · {v.version} · {v.status}</small>)}</span><ChevronDown/>
       </button>
       {active&&<div className="sharedBody">
         <label>Use saved package <select value={picks[group]||0} onChange={e=>pick({...picks,[group]:Number(e.target.value)})}>{mods.map((v,i)=><option key={i} value={i}>{name(v.path)} · {v.version} · {v.files.length} files</option>)}</select></label>
         <small>{m.source}</small>
         {runners.map(r=>{
           const local=mods.find(v=>v.path===r.path);
           const match=data.matches.some(v=>v.group===group&&v.path===r.path);
           const issue=data.errors.some(e=>e.path===r.path);
           const status=r.offline?"Offline":r.review||issue?"Review runner":local?local.version+" · "+local.status:match?"Matching files · Ownership unknown":available(r)?"Not installed":"Inventory only";
           return <div className="sharedRow" key={r.path}>
             <div><strong>{label(r)}</strong><small>{r.path}</small></div>
             <span>{status}</span>
             {available(r)&&!issue&&(local?local.copy&&r.name==="Tequila"?<button disabled={busy} onClick={()=>preview(local,r,true)}>Remove copy</button>:r.path===current&&r.mode!=="Inventory only"?<button onClick={()=>open(local.id)}>Open mod</button>:null:!match&&<button className="primary" disabled={busy} onClick={()=>preview(m,r)}>Install on {label(r)}</button>)}
           </div>
         })}
         {error&&<p role="alert">{error}</p>}
       </div>}
     </article>
   })}
   {(!expanded||!shown.some(([g])=>g===expanded))&&error&&<p role="alert">{error}</p>}
   {plan&&<dialog className="runnerDialog" aria-label="Review transfer" ref={el=>{if(el&&!el.open)el.showModal()}} onCancel={e=>{e.preventDefault();if(!busy)review(undefined)}}>
    <div className="line"><h2>{plan.request.remove?"Remove copy":"Install from library"}</h2><button disabled={busy} aria-label="Close review" onClick={()=>review(undefined)}><X/></button></div>
    <h3>{plan.details.name} · {plan.details.version}</h3>
    <p>{plan.request.remove?"Remove only the listed files, including settings.":"Saved files and tracked settings from "+name(plan.request.from)+". Live edits, version history and frameworks are excluded."}</p>
    <strong>{name(plan.request.target)}</strong><p>{plan.request.target}</p>
    <div className="sharedFiles">{plan.details.files.map(f=><code key={f}>{f}</code>)}</div>
    <p>Compatibility and activation are unverified. Check loaders in the destination launcher. No existing files will be replaced.</p>
    <label><input type="checkbox" checked={ok} onChange={e=>approve(e.target.checked)}/> I trust this package, backed up settings and closed the game and launchers.</label>
    <button className="wide primary" disabled={busy||!ok} onClick={()=>run(plan.request.target)}>{plan.request.remove?"Confirm removal":"Confirm installation"}</button>
   </dialog>}
 </section>
}
