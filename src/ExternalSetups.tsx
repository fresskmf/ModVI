import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {PackageCheck} from "lucide-react";
import Dependencies from "./Dependencies";
import {publish,prune} from "./notices";
import {checkRelease,labelFor} from "./releaseChecks";

type RecordRow={id:number;source:string;status:string;archive:string;installer:string;checked:string};
type Props={library:string;runner:string;revision:number;updates:boolean;refreshId:number;filter:string};
function repo(row:RecordRow){
 const base=row.source.split(" · ")[0].split("/releases")[0];
 return /^https:\/\/github\.com\/[^/]+\/[^/]+\/?$/i.test(base)?base.replace(/\/$/,""):"";
}
function active(row:RecordRow){return ["Files verified","Confirmed by you"].includes(row.status)}

export default function ExternalSetups({library,runner,revision,updates,refreshId,filter}:Props){
 const scope=JSON.stringify([runner,library]);
 const [rows,set]=useState<RecordRow[]>([]);
 const [details,inspect]=useState(0);
 const [busy,wait]=useState(false),[error,fail]=useState("");
 const [latest,show]=useState<Record<number,string>>({});
 useEffect(()=>{
   let alive=true;
   invoke<RecordRow[]>("setup_records",{library,runner,id:0,action:"list"})
     .then(data=>{if(alive){set(data);prune(scope,"setup:",data.filter(active).map(row=>"setup:"+repo(row)))}}).catch(e=>{if(alive)fail(String(e))});
   return()=>{alive=false};
 },[library,runner,revision]);
 useEffect(()=>{
   let alive=true;
   show({});
   if(!refreshId&&localStorage.getItem("modvi.modChecks")==="off")return;
   const checked=new Set<string>();
   for(const row of rows){
     const url=repo(row);
     if(!url||!active(row)||checked.has(url))continue;
     checked.add(url);
     const version=row.source.split(" · ")[1]||"";
     checkRelease(url,version,false,refreshId>0)
       .then(r=>{if(alive){
         show(s=>({...s,[row.id]:labelFor(r)}));
         publish(scope,"setup:"+url,r.relation==="newer"?[{id:r.tag_name,page:"Updates",title:"Publisher update · "+url.split("/").pop()+" "+r.tag_name}]:[]);
       }})
       .catch(()=>{if(alive)show(s=>({...s,[row.id]:"Release check unavailable"}))});
   }
   return()=>{alive=false};
 },[rows,refreshId]);
 async function action(id:number,action:string){
   fail("");wait(true);
   try{
     if(action!=="verify"&&!await invoke<boolean>("approve",{question:action==="forget"?"Forget this setup record? Installed files and archived copies will remain.":"Mark this version installed based on your own checks? This is a manual confirmation."}))return;
     set(await invoke<RecordRow[]>("setup_records",{library,runner,id,action}));
   }catch(e){fail(String(e))}finally{wait(false)}
 }
 const visible=rows.filter(r=>updates?!!latest[r.id]&&latest[r.id]!=="Up to date":r.source.toLowerCase().includes(filter.toLowerCase()));
 if(!visible.length&&!error)return null;
 return <aside className="workCard">
   <div className="cardTop"><span className="workIcon"><PackageCheck/></span>
   <div><h2>Publisher setups</h2><p>Tracked separately. Use the publisher’s tool for removal or rollback.</p></div></div>
   {error&&<p role="alert">{error}</p>}
   {visible.map(r=><details key={r.id} open={updates}>
     <summary>{r.source} · {r.status}{latest[r.id]?" · "+latest[r.id]:""}</summary>
     <p>{r.checked||"Awaiting a file check. Installation is unconfirmed."}</p>
     <button aria-expanded={details===r.id} onClick={()=>inspect(details===r.id?0:r.id)}>Dependencies</button>
     {details===r.id&&<Dependencies source={r.source} runner={runner}/>}
     <small>Installer</small><code>{r.installer}</code>
     <small>Previous mapped files, if any</small><code>{library}/{r.archive}</code>
     <div className="actions">
       <button disabled={busy} onClick={()=>action(r.id,"verify")}>Verify files</button>
       {!active(r)&&<button disabled={busy} onClick={()=>action(r.id,"confirm")}>Confirm manually</button>}
       {repo(r)&&<button disabled={busy} onClick={()=>window.dispatchEvent(new CustomEvent("modvi-setup",{detail:repo(r)}))}>Review release</button>}
       <button disabled={busy} onClick={()=>action(r.id,"forget")}>Forget record</button>
     </div>
   </details>)}
 </aside>
}
