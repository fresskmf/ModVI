import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import "./Packages.css";
type Mod={name:string;source:string;files:Record<string,string>;disabled:boolean};
type Model={mods:Record<string,Mod>;issues:Record<string,string[]>;undo:boolean};
type Props={runner:string;library:string;entries:{path:string}[];refresh:()=>Promise<void>};
export default function Packages({runner,library,entries,refresh}:Props){
 const [model,setModel]=useState<Model>({mods:{},issues:{},undo:false});
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[name,setName]=useState("");
 const [selected,pick]=useState<string[]>([]);
 const mods=Object.entries(model.mods);
 const owned=new Set(mods.flatMap(([,m])=>Object.keys(m.files)));
 const local=entries.map(e=>e.path.replace(/\\/g,"/")).filter(f=>f.startsWith("mods/")).map(f=>f.slice(5)).filter(f=>!owned.has(f));
 async function run(action="list",id="",arg:unknown=null,question=""){
 if(question&&!window.confirm(question+"\nClose VODKA and the game before continuing."))return false;
 setBusy(true);setError("");
 try{
 const result=await invoke<Model>("manage",{runner,library,action,id,arg});
 if(action==="list")setModel(result);else await refresh();
 return true;
 }catch(e){setError(String(e));return false}finally{setBusy(false)}
 }
 useEffect(()=>{void run()},[]);
 return <section className="packages">
 <div className="line"><h1>Packages</h1><button disabled={busy} onClick={()=>void refresh()}>Rescan</button></div>
 <p>{mods.length} managed · {Object.keys(model.issues).length} need review · File deployment only. Check VODKA switches separately.</p>
 {error&&<p role="alert">{error}</p>}
 {busy&&<progress/>}
 <fieldset disabled={busy}>
 {error.includes("Recover")&&<button onClick={()=>run("recover","",null,"Restore the previous files?")}>Recover</button>}
 {model.undo&&<button onClick={()=>run("undo","",null,"Restore the last removed package?")}>Undo last removal</button>}
 {local.length>0&&<details><summary>Track existing mod files ({local.length})</summary>
 <p>Only select files owned by this package. Tracking allows ModVI to remove these files.</p>
 <input placeholder="Package name" value={name} onChange={e=>setName(e.target.value)}/>
 {local.map(f=><label key={f}><input type="checkbox" checked={selected.includes(f)} onChange={e=>pick(e.target.checked?[...selected,f]:selected.filter(x=>x!==f))}/>{f}</label>)}
 <button disabled={!name.trim()||!selected.length} onClick={()=>run("adopt",name,selected)}>Track selected files</button></details>}
 {!mods.length&&!busy&&<p>Install a package with Add mod or track a native file above. Library shows individual files.</p>}
 {mods.map(([id,m])=><aside key={id}>
 <div className="line"><h2>{m.name}</h2><small>{m.disabled?"Disabled":"Deployed"}</small></div>
 <p>{m.source}</p>
 {model.issues[id]&&<div className="warn">{model.issues[id].map(f=><code key={f}>{f}</code>)}
 <div className="actions"><button onClick={()=>run("sync",id,null,"Accept the files currently on disk?")}>Adopt edits</button>
 <button onClick={()=>run("restore",id,null,"Restore backed up files over external changes?")}>Restore files</button></div></div>}
 <details><summary>{Object.keys(m.files).length} files</summary>{Object.keys(m.files).map(f=><code key={f}>mods/{f}</code>)}</details>
 <div className="actions"><button onClick={()=>run("toggle",id,null,(m.disabled?"Enable ":"Disable ")+m.name+"?")}>{m.disabled?"Enable":"Disable"}</button>
 <button onClick={()=>run("remove",id,null,"Remove "+m.name+"? Keep deployed configuration files and replace the previous undo point.")}>Uninstall</button></div>
 </aside>)}
 </fieldset></section>
}
