import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import "./Packages.css";
type Version={source:string;files:Record<string,string>};
type Release={tag_name:string;body:string|null;assets:{name:string;id:number}[]};
type Mod={previous_settings:Record<string,string>;native:boolean;parked:string[];builds:Version[];compatibility:string;fork?:Version;official?:Version;dev:string;pin:boolean;beta:boolean;retain:number;history:Version[];next?:Version;name:string;source:string;files:Record<string,string>;disabled:boolean};
type Model={original:boolean;interrupted:{id:string;source:string;lines:string[];token:string}[];activity:{time:number;text:string}[];profiles:Record<string,Record<string,Mod>>;profile:string;mods:Record<string,Mod>;issues:Record<string,string[]>;undo:boolean};
type Props={page:string;runner:string;library:string;entries:{path:string}[];refresh:()=>Promise<void>};
export default function Packages({page,runner,library,entries,refresh}:Props){
 const [model,setModel]=useState<Model>({original:false,interrupted:[],activity:[],profile:"",profiles:{},mods:{},issues:{},undo:false});
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[name,setName]=useState("");
 const [notice,notify]=useState("");
 const [estimate,setEstimate]=useState<{count:number;blobs:number;bytes:number;token:string}>();
 const [view,setView]=useState(localStorage.getItem("modvi.packageView")||"List");
 const [editor,edit]=useState<{id:string;path:string;hash:string;text:string}>();
 async function openSettings(id:string,path:string){
 try{const doc=await invoke<{hash:string;text:string}>("manage",{runner,library,action:"readConfig",id,arg:{path}});edit({id,path,...doc})}catch(e){setError(String(e))}
 }
 const [detail,inspect]=useState("");
 const home=page==="Library", changes=page==="Changes", forks=page==="My Forks", updates=page==="Updates", profiles=page==="Profiles";
 useEffect(()=>{find("");inspect("");setEstimate(undefined)},[page])
 async function calculate(){
 setBusy(true);setError("");
 try{setEstimate(await invoke("manage",{runner,library,action:"estimate",id:"",arg:null}))}catch(e){setError(String(e))}finally{setBusy(false)}
 }
 const [filter,find]=useState("");
 const [queue,setQueue]=useState<{id:string;asset:number;tag:string;name:string}[]>([]);
 const [completed,progress]=useState(0);
 async function processQueue(){
   setBusy(true);setError("");progress(0);
   try{
     for(const [index,job] of queue.entries()){
       notify("Inspecting "+job.name);
       await invoke("manage",{runner,library,action:"stage",id:job.id,arg:{tag:job.tag,asset:job.asset}});
       progress(index+1);
     }
     setQueue([]);await run();notify("Downloads verified. Review staged files before applying.");
   }catch(e){await run();setError(String(e));notify("Queue stopped. Completed previews are preserved.")}
   finally{setBusy(false)}
 }
 const [source,setSource]=useState<{path:string;mods:Model["mods"]}>();
 async function browse(){
 setBusy(true);setSource(undefined);setError("");
 try{
 const path=await invoke<string|null>("choose_folder",{library:false});
 if(path){
 const data=await invoke<Model>("manage",{runner:path,library,action:"list",id:"",arg:null});
 setSource({path,mods:data.mods});
 }
 }catch(e){setError(String(e))}finally{setBusy(false)}
 }
 const [profile,setProfile]=useState("");
 async function transfer(which?:string){
 try{
 const data=which!==undefined?JSON.stringify(await invoke("manage",{runner,library,action:"export",id:which,arg:null}),null,2):null;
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
 const upstream=m.official?.source||m.source;if(!upstream.startsWith("https://github.com/")||m.pin||m.next)continue;
 const link=upstream.split(" · ")[0].split("/releases")[0];
 invoke<Release>("check_release",{link,beta:m.beta}).then(r=>{if(active)check(c=>({...c,[id]:r}))}).catch(e=>{if(active)check(c=>({...c,[id]:String(e)}))})
 }
 return()=>{active=false};
 },[model]);
 const owned=new Set(mods.flatMap(([,m])=>Object.keys(m.files).flatMap(f=>[f,f+".disabled"])));
 const external=entries.map(e=>e.path.split("\\").join("/")).filter(f=>!f.toLowerCase().endsWith(".disabled")&&!f.includes("/.disabled/")&&(!f.startsWith("mods/")||!owned.has(f.slice(5))));
 const warning=external.length?"Unmanaged files may remain active: "+external.join(", "):"";
 const visible=mods.filter(([id,m])=>(!changes||model.issues[id])&&(!updates||m.next||(m.official?.source||m.source).includes("github.com/"))&&[m.name,m.source].join(" ").toLowerCase().includes(filter.toLowerCase())).sort(([,x],[,y])=>forks?Number(!!y.fork)-Number(!!x.fork):x.name.localeCompare(y.name));
 const local=entries.map(e=>e.path.replace(/\\/g,"/")).filter(f=>f.startsWith("mods/")).map(f=>f.slice(5)).filter(f=>!owned.has(f));
 async function run(action="list",id="",arg:unknown=null,question=""){
 if(question&&!await invoke<boolean>("approve",{question:question+"\nClose the runner and game before continuing."}))return false;
 setBusy(true);setError("");
 try{
 const result=await invoke<Model>("manage",{runner,library,action,id,arg});
 if(action==="list")setModel(result);else await refresh();
 return true;
 }catch(e){setError(String(e));return false}finally{setBusy(false)}
 }
 useEffect(()=>{void run()},[]);
 return <section className="packages">
 <div className="line"><h1>{page}</h1><button disabled={busy} onClick={()=>void refresh()}>Rescan</button></div>
 <div className="banner"><div className="eyebrow">ACTIVE SETUP</div><h1>{model.profile||"Default"}</h1>
 <div>{mods.length} managed · {mods.filter(([,m])=>!m.disabled).length} deployed · {Object.keys(model.issues).length} need review</div></div>
 {model.interrupted.map(row=><aside key={row.id} className="warn"><h2>Interrupted installation</h2><p>{row.source}</p>{row.lines.map(line=><code key={line}>{line}</code>)}<button disabled={busy} onClick={()=>run("recoverInstall",row.id,row.token,"Remove only matching new files and close this incomplete record? Modified and pre-existing files will remain.")}>Recover installation</button></aside>)}
 {(profiles||model.profile==="Vanilla")&&warning&&<p className="warn">{warning}</p>}
 {changes&&<aside><h2>Library storage</h2><p>Review rollback entries beyond your limits and unused data across the library. Saved profiles, exports, recovery records and personal builds stay protected.</p>
 <button disabled={busy} onClick={calculate}>Estimate cleanup</button>
 {estimate&&<><p>{estimate.count} rollback entries · {estimate.blobs} unused files · {estimate.bytes.toLocaleString()} bytes reusable inside SQLite</p>
 <button disabled={busy||!(estimate.count||estimate.blobs)} onClick={()=>run("clean","",estimate.token,"Remove the reviewed rollback entries and unused data? This cannot be undone.")}>Approve cleanup</button></>}</aside>}
 {forks&&<p>Personal builds appear first. Link packaged output from your development folder. Each build has a content ID and separate settings. Switch back to the original at any time.</p>}
 {updates&&<p>Review GitHub releases and queue a ZIP for a file preview. Pinned versions are skipped.</p>}
 {!profiles&&<div className="actions"><input aria-label="Filter packages" placeholder="Find a package" value={filter} onChange={e=>find(e.target.value)}/>{home&&["List","Grid","Table"].map(v=><button key={v} aria-pressed={view===v} onClick={()=>{setView(v);localStorage.setItem("modvi.packageView",v)}}>{v}</button>)}</div>}
 <details open={changes}><summary>Activity · {model.activity.length}</summary>{model.activity.map((e,i)=><p key={i}>{e.time?new Date(e.time*1000).toLocaleString()+" · ":""}{e.text}</p>)}</details>
 {editor&&<div className="settingsEdit" role="dialog" aria-label="Edit settings"><aside><h2>{editor.path}</h2><p>Editing {model.mods[editor.id]?.source} · the previous settings are kept for undo.</p>
 <textarea aria-label="Settings text" spellCheck={false} value={editor.text} onChange={e=>edit({...editor,text:e.target.value})}/>
 <div className="actions">
 <button disabled={busy} onClick={()=>edit(undefined)}>Cancel</button>
 {model.mods[editor.id]?.previous_settings?.[editor.path]&&<button disabled={busy} onClick={()=>run("undoConfig",editor.id,editor,"Restore the previous settings?")}>Restore previous</button>}
 <button className="primary" disabled={busy} onClick={()=>run("saveConfig",editor.id,editor,"Save these settings to the selected build?")}>Save settings</button></div>
 {error&&<p role="alert">{error}</p>}</aside></div>}
 {notice&&<p role="status">{notice}</p>}
 {queue.length>0&&<aside><h2>Download queue</h2>{queue.map(j=><p key={j.id}>{j.name}</p>)}<progress value={completed} max={queue.length}/><div className="actions"><button disabled={busy} onClick={processQueue}>Download for review</button><button disabled={busy} onClick={()=>setQueue([])}>Clear</button></div></aside>}
 {error&&<p role="alert">{error}</p>}
 {busy&&<progress/>}
 <fieldset disabled={busy}>
 {(home||profiles)&&<details><summary>Copy from another runner · experimental</summary>
 <p>Use a shared library. Copy the saved version and settings, then check compatibility before enabling.</p>
 <button onClick={browse}>Choose source runner</button>
 {source&&<><code>{source.path}</code>{!Object.keys(source.mods).length&&<p>No managed packages here.</p>}
 {Object.entries(source.mods).map(([id,m])=><button key={id} onClick={()=>run("migrate",id,source.path,"Copy saved "+m.name+" to this runner as disabled?")}>{m.name} · {m.source}</button>)}</>}
 </details>}
 {(home||profiles)&&<details open={profiles}><summary>Profiles · {model.profile||"Current setup"}</summary>
 <p>Save the current versions, settings and enabled states. Vanilla disables managed mods only. JSON exports protect exact versions and settings in this runner’s library. Keep the database with your exports.</p>
 <div className="actions"><input aria-label="New profile name" placeholder="New profile name" value={profile} onChange={e=>setProfile(e.target.value)}/>
 <button disabled={!profile} onClick={()=>run("snapshot",profile)}>Save snapshot</button>
 <button disabled={!profile} onClick={()=>transfer()}>Import JSON</button>
 <button onClick={()=>transfer("")}>Export current</button></div>
 {["Vanilla",...Object.keys(model.profiles)].map(n=><div key={n} className="actions"><b>{n}</b>
 <button onClick={()=>run("switch",n,null,"Apply "+n+" and save this setup as Previous? "+(n==="Vanilla"?warning:""))}>Apply</button>
 {n!=="Vanilla"&&<><button disabled={!profile} onClick={()=>run("duplicate",profile,n)}>Duplicate</button>
 <button onClick={()=>transfer(n)}>Export</button>
 <button onClick={()=>run("deleteProfile",n,null,"Delete saved profile "+n+"?")}>Delete</button></>}</div>)}</details>}
 {error.includes("Recover")&&<button onClick={()=>run("recover","",null,"Restore the previous files?")}>Recover</button>}
 {ready.length>1&&<button className="primary" onClick={()=>run("upgrade","",ready,"Apply all "+ready.length+" reviewed updates?")}>Apply all staged updates ({ready.length})</button>}
 {model.undo&&<button onClick={()=>run("undo","",null,"Restore the last removed package?")}>Undo last removal</button>}
 {home&&local.length>0&&<details><summary>Track existing mod files ({local.length})</summary>
 <p>Only select files owned by this package. Tracking allows ModVI to remove these files.</p>
 <input placeholder="Package name" value={name} onChange={e=>setName(e.target.value)}/>
 {local.map(f=><label key={f}><input type="checkbox" checked={selected.includes(f)} onChange={e=>pick(e.target.checked?[...selected,f]:selected.filter(x=>x!==f))}/>{f}</label>)}
 <button disabled={!name.trim()||!selected.length} onClick={()=>run("adopt",name,selected)}>Track selected files</button></details>}
 {!visible.length&&!busy&&!profiles&&<p>{changes?"No managed file changes to review.":updates?"No matching GitHub packages.":"Use Add mod or track an existing file. Inventory lists individual files."}</p>}
 {!profiles&&<div className={"collection "+(home?view:"List")}>{visible.map(([id,m])=><aside key={id} className={detail===id?"expanded":""}><Artwork mod={m} id={runner+id}/>
 <div className="line"><h2>{m.name}</h2><small>{model.issues[id]?"Review files":m.disabled?"Disabled":m.parked.length?"Partially enabled":"Deployed"}</small></div>
 <p>{m.source}</p>
 {home&&checks[id]&&typeof checks[id]!=="string"&&(checks[id] as Release).tag_name!==(m.official?.source||m.source).split(" · ")[1]&&<small>Upstream release · {(checks[id] as Release).tag_name}</small>}
 <div className="actions">
 {home&&<button aria-expanded={detail===id} onClick={()=>inspect(detail===id?"":id)}>{detail===id?"Close details":"Details"}</button>}
 <button disabled={!!model.issues[id]} onClick={()=>run("toggle",id,null,(m.disabled?"Enable ":"Disable ")+m.name+"? "+(model.original&&Object.keys(m.files).some(f=>/^[^/]+\.(dll|asi)$/i.test(f))?"Use VODKA’s .disabled filenames and keep companion files.":"Use file management. Disabled files are stored in your library and removed from the runner.")+" Compatibility: "+(m.compatibility||"Unknown"))}>{m.disabled?"Enable":"Disable"}</button>
 {m.fork&&<small>Personal build linked</small>}{m.next&&<small>Update staged</small>}</div>
 {(!home||detail===id||!!model.issues[id])&&<>
 {checks[id]&&typeof checks[id]!=="string"&&<details><summary>Release notes · {(checks[id] as Release).tag_name}</summary><p style={{whiteSpace:"pre-wrap"}}>{(checks[id] as Release).body||"No release notes published."}</p></details>}
 <div className="actions">
 <button onClick={()=>run("pin",id)}>{m.pin?"Unpin":"Pin version"}</button>
 <button onClick={()=>run("beta",id)}>{m.beta?"Include prereleases":"Stable releases"}</button>
 <label>Versions to keep <select value={m.retain||3} onChange={e=>run("retain",id,Number(e.target.value),"Change retention? Review cleanup separately in Changes.")}>{[1,2,3,5,10,20].map(n=><option key={n}>{n}</option>)}</select></label></div>
 <div className="actions">{Object.keys(m.files).filter(f=>/\.(ini|cfg|json|toml|yaml|yml|xml)$/i.test(f)).map(f=><button key={f} disabled={!!model.issues[id]} onClick={()=>openSettings(id,f)}>Edit {f}</button>)}</div>
 <label>My compatibility rating for this runner <select value={m.compatibility||"Unknown"} onChange={e=>run("compatibility",id,e.target.value)}>{["Unknown","Working","Incompatible"].map(status=><option key={status}>{status}</option>)}</select></label>
 <details open={forks||!!m.fork}><summary>Personal build {m.official?"· active":""}</summary>
 <p>Choose only your packaged output. Linking makes a preview copy.</p>
 <button onClick={async()=>{try{const path=await invoke<string|null>("build_folder");if(path)await run("linkDev",id,path)}catch(e){setError(String(e))}}}>Link folder</button>
 {m.fork&&<><code>{m.dev}</code><button onClick={()=>run("linkDev",id,m.dev)}>Refresh preview</button>
 {Object.entries(m.fork.files).map(([f,h])=><code key={f}>{m.files[f]===h?"Same":m.files[f]?"Changed":"New"} · {f}</code>)}
 <p>{m.fork.source}</p><button disabled={m.pin} onClick={()=>run("switchBuild",id,"fork","Use this trusted personal build with its own settings?")}>Use personal build</button>
 {m.builds.filter(b=>b.source!==m.fork?.source&&b.source!==m.source).map(b=><button key={b.source} disabled={m.pin} onClick={()=>run("switchBuild",id,b.source,"Restore this personal build and its settings?")}>Restore {b.source}</button>)}</>}
 {m.official&&<button onClick={()=>run("switchBuild",id,"official","Restore the original package?")}>Restore original</button>}</details>
 {!m.official&&m.history.map((v,i)=><button key={i} disabled={m.pin} onClick={()=>run("rollback",id,i,"Return to "+v.source+"?")}>Restore {v.source}</button>)}
 {checks[id]&&(()=>{const r=checks[id];if(typeof r==="string")return <p>{r}</p>;
 if(r.tag_name===(m.official?.source||m.source).split(" · ")[1])return <small>Current release</small>;
 return <details open><summary>Upstream release · {r.tag_name}</summary><p>{r.body?.slice(0,3500)}</p>{m.official?<p>Restore original to update from upstream.</p>:r.assets.map(a=><button key={a.id} onClick={()=>{setQueue(q=>[...q.filter(j=>j.id!==id),{id,asset:a.id,tag:r.tag_name,name:a.name}]);notify("Added to download queue")}}>Queue {a.name}</button>)}</details>})()}
 {m.next&&<><details open><summary>Staged · {m.next.source}</summary>
 {Array.from(new Set([...Object.keys(m.files),...Object.keys(m.next.files)])).map(f=><code key={f}>{!m.files[f]?"+ ":/\.(ini|cfg|json|toml|yaml|yml|xml)$/i.test(f)?"Keep ":!m.next!.files[f]?"Remove ":m.files[f]===m.next!.files[f]?"Same ":"Replace "}{f}</code>)}</details>
 <div className="actions"><button disabled={m.pin} onClick={()=>run("upgrade",id,[id],"Install this trusted release and keep current settings?")}>Apply update</button><button onClick={()=>run("cancel",id)}>Discard</button></div></>}
 {model.issues[id]&&<div className="warn">{model.issues[id].map(f=><code key={f}>{f}</code>)}
 <div className="actions"><button onClick={()=>run("sync",id,null,"Accept the files currently on disk?")}>Adopt edits</button>
 <button onClick={()=>run("restore",id,null,"Restore backed up files over external changes?")}>Restore files</button></div></div>}
 <details><summary>{Object.keys(m.files).length} files</summary>{Object.keys(m.files).map(f=><code key={f}>mods/{f}</code>)}</details>
 <div className="actions">
 <button onClick={()=>run("remove",id,null,"Remove "+m.name+"? Keep deployed configuration files and replace the previous undo point.")}>Uninstall</button></div>
 </>}
 </aside>)}</div>}
 </fieldset></section>
}
function Artwork({mod,id}:{mod:Mod;id:string}){
 const key="modvi.art."+id;
 const [custom,setArt]=useState(localStorage.getItem(key)||"");
 const [failed,fail]=useState(false);
 const [problem,warn]=useState("");
 const match=mod.source.match(/^https:\/\/github\.com\/([\w.-]+)\/([\w.-]+)/);
 const auto=match&&localStorage.getItem("modvi.art")!=="off"?"https://opengraph.githubassets.com/1/"+match[1]+"/"+match[2]:"";
 function save(data:string){try{localStorage.setItem(key,data);setArt(data);fail(false);warn("")}catch{warn("Artwork storage full.")}}
 return <div className="cover">
 {(custom||auto)&&!failed?<img alt="" src={custom||auto} onError={()=>fail(true)}/>:<div className="art ocean">{mod.name.slice(0,2).toUpperCase()}</div>}
 <label>Choose art<input type="file" accept="image/png,image/jpeg,image/webp" onChange={e=>{
 const file=e.target.files?.[0];if(!file)return;
 if(file.size>500000||!["image/png","image/jpeg","image/webp"].includes(file.type)){warn("Use PNG, JPEG or WebP under 500 KB.");return}
 const reader=new FileReader();reader.onload=()=>save(String(reader.result));reader.readAsDataURL(file)
 }}/></label>
 {custom&&<button onClick={()=>save("")}>Reset</button>}{problem&&<small>{problem}</small>}
 </div>
}
