import {useState} from "react";
import {invoke} from "@tauri-apps/api/core";

export default function Backups({library,activate}:{library:string;activate:(folder:string)=>void}) {
 const [busy,setBusy]=useState(false), [message,show]=useState(""), [copy,setCopy]=useState("");
 async function transfer(mode:string) {
   setBusy(true);show("");setCopy("");
   try{
     const path=await invoke<string|null>("library_snapshot",{library,mode});
     if(!path)return;
     if(mode==="restore")setCopy(path);
     show((mode==="backup"?"Backup verified":mode==="restore"?"Restored to a new library":"Integrity verified")+" · "+path);
   }catch(e){show(String(e))}finally{setBusy(false)}
 }
 return <aside className="workCard"><h2>Library backups</h2>
   <p>Includes managed versions, profiles, tracked settings and archived packages. Saves, live runner files, custom artwork and app preferences are separate. Resolve external edits first.</p>
   <div className="actions">
   <button className="primary" disabled={busy||!library} onClick={()=>transfer("backup")}>Create backup</button>
   <button disabled={busy} onClick={()=>transfer("verify")}>Verify</button>
   <button disabled={busy} onClick={()=>transfer("restore")}>Restore a copy</button>
   </div>
   <p>Choose a parent folder for each new copy. Restore only trusted snapshots. Switching libraries leaves deployed files alone. Review Changes before applying a profile.</p>
   {busy&&<progress/>}{message&&<p role="status" style={{overflowWrap:"anywhere"}}>{message}</p>}
   {copy&&<button onClick={()=>{activate(copy);setCopy("")}}>Use restored library</button>}
 </aside>
}
