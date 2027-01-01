import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {Box,ChevronRight,RefreshCw,Search,X} from "lucide-react";
import type {Saved} from "./Runners";
import "./SharedLibrary.css";
import Packages from "./Packages";
import SharedDetails from "./SharedDetails";

export type SharedMod={path:string;id:string;name:string;group:string;version:string;source:string;files:string[];status:string;copy:boolean};
type Snapshot={rows:SharedMod[];errors:{path:string;message:string;recovery?:boolean}[];matches:{path:string;group:string}[]};
type Plan={token:string;name:string;version:string;source:string;files:string[]};
type Request={from:string;target:string;id:string;remove:boolean};
type Props={revision:number;filter:string;library:string;runners:Saved[];current:string;manage:()=>void;entries:React.ComponentProps<typeof Packages>["entries"];refresh:()=>Promise<void>};
const label=(r:Saved)=>r.alias||r.name;
const available=(r:Saved)=>!r.offline&&!r.review&&(r.mode!=="Inventory only"||r.name==="Tequila");
export default function SharedLibrary({revision,filter,library,runners,current,manage,entries,refresh}:Props){
 const [data,set]=useState<Snapshot>({rows:[],errors:[],matches:[]});
 const [query,search]=useState(""),[group,selectMod]=useState(""),[error,fail]=useState(""),[notice,say]=useState("");
 const [busy,wait]=useState(false),[serial,rescan]=useState(0);
 const [plan,review]=useState<{request:Request;details:Plan}>(),[ok,approve]=useState(false);
 const [picks,pick]=useState<Record<string,string>>({});
 const paths=runners.filter(r=>!r.offline&&!r.review).map(r=>r.path);
 const key=JSON.stringify(paths);
 const name=(p:string)=>{const r=runners.find(r=>r.path===p);return r?label(r):p};
 const call=<T,>(action:string,arg:unknown)=>invoke<T>("shared_library",{action,library,paths,arg});
 useEffect(()=>{
   let live=true;
   wait(true);fail("");review(undefined);
   call<Snapshot>("list",null).then(d=>{if(live)set(d)}).catch(e=>{if(live){fail(String(e));set({rows:[],errors:[],matches:[]})}}).finally(()=>{if(live)wait(false)});
   return()=>{live=false}
 },[library,key,serial,revision]);
 const groups=new Map<string,SharedMod[]>();
 for(const row of data.rows){const list=groups.get(row.group)||[];list.push(row);groups.set(row.group,list)}
 const shown=[...groups.entries()].filter(([,mods])=>mods.some(m=>(!filter||m.path===filter)&&[m.name,m.source,name(m.path)].join(" ").toLowerCase().includes(query.toLowerCase()))).sort((a,b)=>a[1][0].name.localeCompare(b[1][0].name));
 async function preview(m:SharedMod,r:Saved,remove=false){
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
     say(name(target)+" · "+(recover?"Recovered":plan!.details.name+(plan!.request.remove?" removed":" installed. Verify loading in game.")));
     if(target===current)await refresh();
   }catch(e){fail(String(e));return}
   finally{review(undefined);wait(false)}
   rescan(n=>n+1);
 }
 const mods=groups.get(group)||[];
 const index=Math.max(0,mods.findIndex(v=>v.path===(picks[group]||filter||current)));
 const m=mods[index];
 const managed=m&&m.path===current&&runners.some(r=>r.path===current&&available(r)&&r.mode!=="Inventory only");
 const [scroll,remember]=useState(0);
 function back(){
   selectMod("");fail("");review(undefined);
   requestAnimationFrame(()=>{
     document.querySelector("main")?.scrollTo(0,scroll);
     document.querySelector<HTMLButtonElement>('[data-group="'+CSS.escape(group)+'"]')?.focus({preventScroll:true})
   })
 }
 useEffect(()=>{
   if(!group)return;
   const reset=()=>selectMod("");
   const escape=(e:KeyboardEvent)=>{if(!managed&&e.key==="Escape"&&!e.defaultPrevented&&!document.querySelector('dialog[open],[role="dialog"]'))back()};
   window.addEventListener("modvi-index",reset);
   window.addEventListener("keydown",escape);
   document.querySelector<HTMLButtonElement>(".sharedLibrary .return")?.focus({preventScroll:true});
   return()=>{window.removeEventListener("keydown",escape);window.removeEventListener("modvi-index",reset)}
 },[group,managed]);
 const initialSection=picks[group]===undefined?"Overview":"Runners";
 const panel=m&&<div className="sharedBody">
         <label>Selected installation <select value={index} onChange={e=>pick({...picks,[group]:mods[Number(e.target.value)].path})}>{mods.map((v,i)=><option key={i} value={i}>{name(v.path)} · {v.version} · {v.files.length} {v.files.length===1?"file":"files"}</option>)}</select></label>
         <small>{m.source}</small><small>Select an installation above, then open Personal builds to switch its active build.</small>
         {runners.map(r=>{
           const local=mods.find(v=>v.path===r.path);
           const match=data.matches.some(v=>v.group===group&&v.path===r.path);
           const issue=data.errors.some(e=>e.path===r.path);
           const status=r.offline?"Offline":r.review||issue?"Review runner":local?local.version+" · "+local.status:match?"Matching files · Ownership unknown":available(r)?"Not installed":"Inventory only";
           return <div className="sharedRow" key={r.path}>
             <div><strong>{label(r)}</strong><small>{r.path}</small></div>
             <span>{status}</span>
             {available(r)&&!issue&&(local?local.copy&&r.name==="Tequila"?<button disabled={busy} onClick={()=>preview(local,r,true)}>Remove copy</button>:null:!match&&<button className="primary" disabled={busy} onClick={()=>preview(m,r)}>Install on {label(r)}</button>)}
           </div>
         })}

       </div>;
 return <section className="packages sharedLibrary">
   {error&&<p role="alert">{error}</p>}
   {notice&&<p role="status">{notice}</p>}
   {m?managed?<Packages initialSection={initialSection} key={m.id} onBack={back} runnerPanel={panel} initialMod={m.id} page="Library" entries={entries} revision={revision} runner={current} library={library} refresh={refresh}/>:<SharedDetails initialSection={initialSection} key={m.path+m.id} changed={async()=>{rescan(n=>n+1);if(m.path===current)await refresh()}} m={m} library={library} runnerName={name(m.path)} panel={panel} back={back}/>:<>
   <div className="line"><h1>Library</h1><div className="push"/><button onClick={manage}>{runners.length} runners</button><button aria-label="Refresh library" disabled={busy} onClick={()=>rescan(n=>n+1)}><RefreshCw/></button></div>
   <div className="sharedTools"><span>{shown.length} managed {shown.length===1?"mod":"mods"} · Select a mod to view details</span><label><Search/><input type="search" placeholder="Find a mod or runner" value={query} onChange={e=>search(e.target.value)}/></label></div>
   {data.errors.map(e=><aside key={e.path} className="workCard">{name(e.path)} · {e.message} {e.recovery&&<button disabled={busy} onClick={()=>run(e.path,true)}>Recover</button>}</aside>)}
   {busy&&<progress/>}
   {!shown.length&&!busy&&<p>{query?"No matching mods.":filter?"No ModVI packages installed on "+name(filter)+". Choose All runners to copy a saved mod, or open Inventory for external files.":"No saved mods found for these installations. Open a managed runner’s Library to import existing records."}</p>}
   {shown.map(([group,mods])=>{
     const visible=mods.filter(v=>!filter||filter===v.path);
     const item=visible.find(v=>v.path===current)||visible[0];
     return <article className="sharedCard" key={group}>
       <button className="sharedTitle" disabled={busy} data-group={group} onClick={()=>{
         remember(document.querySelector("main")?.scrollTop||0);
         document.querySelector("main")?.scrollTo(0,0);
         pick({});selectMod(group);fail("");say("")
       }}>
         <Box/><strong>{item.name}</strong><span className="sharedBadges">{visible.map(v=><small key={v.path+v.id} data-ok={v.status==="Installed"}>{name(v.path)} · {v.version} · {v.status}</small>)}</span><ChevronRight/>
       </button>
     </article>
   })}
   </>}
   {plan&&<dialog className="runnerDialog" aria-label="Review transfer" ref={el=>{if(el&&!el.open)el.showModal()}} onCancel={e=>{e.preventDefault();if(!busy)review(undefined)}}>
    <div className="line"><h2>{plan.request.remove?"Remove copy":"Install from library"}</h2><button disabled={busy} aria-label="Close review" onClick={()=>review(undefined)}><X/></button></div>
    <h3>{plan.details.name} · {plan.details.version}</h3>
    <p>{plan.request.remove?"Remove only the listed files, including settings.":"Saved files and tracked settings from "+name(plan.request.from)+". Live edits, version history and frameworks are excluded."}</p>
    <strong>{name(plan.request.target)}</strong><p>{plan.request.target}</p>
    <div className="sharedFiles">{plan.details.files.map(f=><code key={f}>{f}</code>)}</div>
    <p>Compatibility and activation are unverified. Check the destination’s framework files. No existing files will be replaced.</p>
    <label><input type="checkbox" checked={ok} onChange={e=>approve(e.target.checked)}/> I trust this package, backed up settings and closed the game and launchers.</label>
    <button className="wide primary" disabled={busy||!ok} onClick={()=>run(plan.request.target)}>{plan.request.remove?"Confirm removal":"Confirm installation"}</button>
   </dialog>}
 </section>
}
