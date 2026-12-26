import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import "./Packages.css";
type Version={source:string;files:Record<string,string>};
type Release={tag_name:string;body:string|null;assets:{name:string;id:number}[]};
type Mod={pin:boolean;beta:boolean;retain:number;history:Version[];next?:Version;name:string;source:string;files:Record<string,string>;disabled:boolean};
type Model={profiles:Record<string,Record<string,Mod>>;profile:string;mods:Record<string,Mod>;issues:Record<string,string[]>;undo:boolean};
type Props={runner:string;library:string;entries:{path:string}[];refresh:()=>Promise<void>};
export default function Packages({runner,library,entries,refresh}:Props){
 const [model,setModel]=useState<Model>({profile:"",profiles:{},mods:{},issues:{},undo:false});
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[name,setName]=useState("");
 const [profile,setProfile]=useState("");
 async function transfer(packages?:Record<string,Mod>){
 try{
 const data=packages?JSON.stringify(Object.values(packages).map(({name,source,files,disabled})=>({name,source,files,disabled})),null,2):null;
 const result=await invoke("profile_file",{data});
 if(result&&!data)await run("import",profile,result);
 }catch(e){setError(String(e))}
 }
 const [selected,pick]=useState<string[]>([]);
 const [checks,check]=useState<Record<string,Release|string>>({});
 const mods=Object.entries(model.mods);
 const ready=mods.filter(([id,m])=>m.next&&!m.pin&&!model.issues[id]).map(([id])=>id);
 useEffect(()=>{let active=true;
 for(const [id,m] of mods){
 if(!m.source.startsWith("https://github.com/")||m.pin||m.next)continue;
 const link=m.source.split(" · ")[0].split("/releases")[0];
 invoke<Release>("check_release",{link,beta:m.beta}).then(r=>{if(active)check(c=>({...c,[id]:r}))}).catch(e=>{if(active)check(c=>({...c,[id]:String(e)}))})
 }
 return()=>{active=false};
 },[model]);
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
 <details><summary>Profiles · {model.profile||"Current setup"}</summary>
 <p>Save the current versions, settings and enabled states. Vanilla removes only managed files. Exported JSON references exact files without bundling them.</p>
 <div className="actions"><input aria-label="New profile name" placeholder="New profile name" value={profile} onChange={e=>setProfile(e.target.value)}/>
 <button disabled={!profile} onClick={()=>run("snapshot",profile)}>Save snapshot</button>
 <button disabled={!profile} onClick={()=>transfer()}>Import JSON</button>
 <button onClick={()=>transfer(model.mods)}>Export current</button></div>
 {["Vanilla",...Object.keys(model.profiles)].map(n=><div key={n} className="actions"><b>{n}</b>
 <button onClick={()=>run("switch",n,null,"Apply "+n+" and save this setup as Previous?")}>Apply</button>
 {n!=="Vanilla"&&<><button disabled={!profile} onClick={()=>run("duplicate",profile,n)}>Duplicate</button>
 <button onClick={()=>transfer(model.profiles[n])}>Export</button>
 <button onClick={()=>run("deleteProfile",n,null,"Delete saved profile "+n+"?")}>Delete</button></>}</div>)}</details>
 {error.includes("Recover")&&<button onClick={()=>run("recover","",null,"Restore the previous files?")}>Recover</button>}
 {ready.length>1&&<button className="primary" onClick={()=>run("upgrade","",ready,"Apply all "+ready.length+" reviewed updates?")}>Apply all staged updates ({ready.length})</button>}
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
 <div className="actions">
 <button onClick={()=>run("pin",id)}>{m.pin?"Unpin":"Pin version"}</button>
 <button onClick={()=>run("beta",id)}>{m.beta?"Include prereleases":"Stable releases"}</button>
 <label>Versions to keep <select value={m.retain||3} onChange={e=>run("retain",id,Number(e.target.value),"Change retention? Older rollback entries may be removed.")}>{[1,2,3,5,10,20].map(n=><option key={n}>{n}</option>)}</select></label></div>
 {m.history.map((v,i)=><button key={i} disabled={m.pin} onClick={()=>run("rollback",id,i,"Return to "+v.source+"?")}>Restore {v.source}</button>)}
 {checks[id]&&(()=>{const r=checks[id];if(typeof r==="string")return <p>{r}</p>;
 if(r.tag_name===m.source.split(" · ")[1])return <small>Current release</small>;
 return <details open><summary>Release available · {r.tag_name}</summary><p>{r.body?.slice(0,3500)}</p>{r.assets.map(a=><button key={a.id} onClick={()=>run("stage",id,{tag:r.tag_name,asset:a.id})}>Preview {a.name}</button>)}</details>})()}
 {m.next&&<><details open><summary>Staged · {m.next.source}</summary>
 {Array.from(new Set([...Object.keys(m.files),...Object.keys(m.next.files)])).map(f=><code key={f}>{!m.files[f]?"+ ":/\.(ini|cfg|json|toml|yaml|yml|xml)$/i.test(f)?"Keep ":!m.next!.files[f]?"Remove ":m.files[f]===m.next!.files[f]?"Same ":"Replace "}{f}</code>)}</details>
 <div className="actions"><button disabled={m.pin} onClick={()=>run("upgrade",id,[id],"Install this trusted release and keep current settings?")}>Apply update</button><button onClick={()=>run("cancel",id)}>Discard</button></div></>}
 {model.issues[id]&&<div className="warn">{model.issues[id].map(f=><code key={f}>{f}</code>)}
 <div className="actions"><button onClick={()=>run("sync",id,null,"Accept the files currently on disk?")}>Adopt edits</button>
 <button onClick={()=>run("restore",id,null,"Restore backed up files over external changes?")}>Restore files</button></div></div>}
 <details><summary>{Object.keys(m.files).length} files</summary>{Object.keys(m.files).map(f=><code key={f}>mods/{f}</code>)}</details>
 <div className="actions"><button onClick={()=>run("toggle",id,null,(m.disabled?"Enable ":"Disable ")+m.name+"?")}>{m.disabled?"Enable":"Disable"}</button>
 <button onClick={()=>run("remove",id,null,"Remove "+m.name+"? Keep deployed configuration files and replace the previous undo point.")}>Uninstall</button></div>
 </aside>)}
 </fieldset></section>
}
