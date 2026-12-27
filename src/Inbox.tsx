import {useEffect,useState} from "react";
import {Bell,BookOpen,ChevronRight} from "lucide-react";
import {read,mark,subscribe} from "./notices";
import guide from "../GUIDE.md?raw";

export function useInbox(scope:string,runner:string,go:(p:string)=>void){
 const [,redraw]=useState(0);
 useEffect(()=>subscribe(()=>redraw(n=>n+1)),[]);
 const scopes=scope?["app",scope,runner]:["app"];
 const items=scopes.flatMap(key=>read(key).map(n=>({...n,key}))).sort((a,b)=>Number(a.read)-Number(b.read)||b.time-a.time);
 const unread=items.filter(n=>!n.read);
 const count=(page:string)=>unread.filter(n=>n.page===page).length;
 const button=<button className="bell" aria-label={"Notifications · "+unread.length+" unread"} title="Notifications" onClick={()=>go("Notifications")}><Bell/>{unread.length>0&&<b>{unread.length}</b>}</button>;
 const panel=<section className="packages inbox">
 <div className="line"><h1>Notifications</h1><button disabled={!unread.length} onClick={()=>scopes.forEach(key=>mark(key))}>Mark all read</button></div>
 <p>Latest checks for this setup. Reading a notice does not apply a change.</p>
 {!items.length&&<aside className="workCard"><h2>No notifications</h2><p>Check Updates for new releases or Changes for file conflicts and recovery.</p></aside>}
 {items.map(n=><button className="noticeRow" key={JSON.stringify([n.key,n.group,n.id])} onClick={()=>{mark(n.key,n.id,n.group);go(n.page)}}>
 <span><small>{!n.read?"Unread · ":""}{n.page} · {new Date(n.time).toLocaleString()}</small>{n.title}</span><ChevronRight/></button>)}
 </section>;
 return {button,panel,count};
}
export function Guide(){
 const [query,set]=useState("");
 const chapters=guide.split(/^## /m).slice(1).filter(s=>s.toLowerCase().includes(query.trim().toLowerCase()));
 return <section className="packages guide"><div className="line"><h1>Help</h1><input type="search" aria-label="Search help" placeholder="Search help" value={query} onChange={e=>set(e.target.value)}/></div>
 {!chapters.length&&<p>No matching topics. Try “backup” or “VISE”.</p>}
 {chapters.map(chapter=>{
   const [heading,...paragraphs]=chapter.trim().split(/\r?\n/).filter(Boolean);
   return <details key={heading+!!query} open={!!query||undefined}><summary><BookOpen/>{heading}</summary>{paragraphs.map(p=><p key={p}>{p}</p>)}</details>
 })}</section>
}
