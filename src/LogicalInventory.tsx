import {useEffect,useState,type ReactNode} from "react";
import {invoke} from "@tauri-apps/api/core";
import {FolderOpen,Package,ChevronDown} from "lucide-react";

type Row={path:string;disk:string|null;kind:string};
type Group={id:string;name:string;source:string;folder:string;files:Row[]};
type Props={runner:string;library:string;query:string;revision:number;entries:{path:string;kind:string;owner?:string|null;framework?:boolean;verified?:boolean|null}[];reveal:(path:string)=>ReactNode};
const key=(s:string)=>s.replace(/\\/g,"/").toLowerCase();
export default function LogicalInventory({runner,library,query,revision,entries,reveal}:Props){
 const [mods,set]=useState<Group[]>([]),[problem,warn]=useState("");
 const [closed,collapse]=useState<string[]>([]);
 useEffect(()=>{let active=true;warn("");
 invoke<Group[]>("logical_inventory",{runner,library}).then(v=>{if(active)set(v)}).catch(e=>{if(active)warn(String(e))});
 return()=>{active=false}},[runner,library,revision]);
 const observed=new Map(entries.map(e=>[key(e.path),e.path]));
 const tracked=new Set(mods.flatMap(m=>m.files.flatMap(f=>f.disk?[key(f.disk)]:[])));
 const extras=entries.filter(e=>e.verified==null&&!tracked.has(key(e.path))).map(e=>({path:e.path,disk:e.path,kind:e.kind}));
 const groups=[...mods].sort((a,b)=>a.name.localeCompare(b.name));
 const protectedGroups=new Map<string,Group>();
 for(const e of entries){
   if(e.verified==null||!e.owner)continue;
   const id=(e.framework?"framework:":"publisher:")+e.owner;
   const group=protectedGroups.get(id)??{id,name:e.owner,source:"",folder:"",files:[] as Row[]};
   group.files.push({disk:e.path,path:e.path,kind:e.verified?(e.framework?"Framework · Verified":"Publisher · Verified"):"Review changes"});
   protectedGroups.set(id,group);
 }
 groups.push(...protectedGroups.values());
 if(extras.length)groups.push({name:"Other files on disk",id:"external",source:"Outside the current deployment",folder:"",files:extras});
 async function open(id:string){
 try{await invoke("manage",{runner,library,action:"openArchive",id,arg:null})}catch(e){warn(String(e))}
 }
 const visible=groups.map(g=>({...g,files:g.files.filter(f=>[g.name,f.path,f.disk,f.kind].join(" ").toLowerCase().includes(query.toLowerCase()))})).filter(g=>g.files.length);
 return <section className="logical">
 {problem&&<p role="alert">{problem}</p>}
 {!visible.length&&!problem&&<p>No matching files.</p>}
 {visible.map(g=><aside key={g.id}><div className="groupHead">
 <button aria-expanded={!closed.includes(g.id)} onClick={()=>collapse(closed.includes(g.id)?closed.filter(id=>id!==g.id):[...closed,g.id])}><Package/>{g.name}<small>{g.files.length} files</small><ChevronDown/></button>
 {g.folder&&<button onClick={()=>open(g.id)}><FolderOpen/>Original package</button>}</div>
 {!closed.includes(g.id)&&g.files.map(f=>{
 const disk=f.disk&&observed.get(key(f.disk));
 return <div className="fileRow" key={f.path+"|"+f.disk}><code>{f.disk||f.path}</code><small>{f.kind}</small>{disk?reveal(disk):<span className="pill">{f.disk?"Missing":"Library only"}</span>}</div>
 })}
 </aside>)}</section>
}
