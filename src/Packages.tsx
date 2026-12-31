import {Activity,ArrowRightLeft,ChevronDown,CheckCircle2,FolderOpen,HardDrive,History,Layers,Plus,SlidersHorizontal,PackageCheck,ArrowLeft,ChevronRight,Star,Search,LayoutGrid,List,Table2,RefreshCw,GitFork,FileText} from "lucide-react";
import {updateLabel} from "./compareCollection";
import {openCollection,type Catalog} from "./Collection";
import {Fragment,useEffect,useState,useRef} from "react";
import {invoke} from "@tauri-apps/api/core";
import "./Packages.css";
import {standaloneAsi,destination,Archive,Documents,Deployment,type Manifest} from "./Manifest";
type Version={manifest?:Manifest;source:string;files:Record<string,string>};
import {publish,prune} from "./notices";
import Frameworks from "./Frameworks";
import Dependencies from "./Dependencies";
import ExternalSetups from "./ExternalSetups";
import {checkRelease,labelFor,type Release} from "./releaseChecks";
type Mod={manifest?:Manifest;previous_settings:Record<string,string>;native:boolean;parked:string[];builds:Version[];compatibility:string;fork?:Version;official?:Version;dev:string;pin:boolean;beta:boolean;retain:number;history:Version[];next?:Version;name:string;source:string;files:Record<string,string>;disabled:boolean};
type Model={original:boolean;interrupted:{id:string;source:string;lines:string[];token:string}[];activity:{time:number;text:string}[];profiles:Record<string,Record<string,Mod>>;profile:string;mods:Record<string,Mod>;issues:Record<string,string[]>;undo:boolean};
export const modSections=["Overview","Dependencies","Release notes","Files","Settings","Versions","Personal builds","Licenses"];
type Props={initialSection?:string;onBack?:()=>void;runnerPanel?:React.ReactNode;initialMod?:string;revision:number;page:string;runner:string;library:string;entries:{path:string;owner?:string|null;framework?:boolean;verified?:boolean|null}[];refresh:()=>Promise<void>};
export default function Packages({initialSection,onBack,runnerPanel,initialMod,revision,page,runner,library,entries,refresh}:Props){
 const [model,setModel]=useState<Model>({original:false,interrupted:[],activity:[],profile:"",profiles:{},mods:{},issues:{},undo:false});
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[name,setName]=useState("");
 const [notice,notify]=useState("");
 const [reset,planReset]=useState<{id:string;token:string;names:string[];files:string[]}>();
 async function reviewReset(id:string){
   setBusy(true);setError("");
   try{const plan=await invoke<{token:string;names:string[];files:string[]}>("manage",{runner,library,action:"reviewReset",id,arg:null});planReset({id,...plan})}
   catch(e){setError(String(e))}finally{setBusy(false)}
 }

 const [estimate,setEstimate]=useState<{count:number;blobs:number;bytes:number;token:string}>();
 const [view,setView]=useState(localStorage.getItem("modvi.packageView")||"List");
 const [editor,edit]=useState<{id:string;path:string;hash:string;text:string}>();
 async function openSettings(id:string,path:string){
 try{const doc=await invoke<{hash:string;text:string}>("manage",{runner,library,action:"readConfig",id,arg:{path}});edit({id,path,...doc})}catch(e){setError(String(e))}
 }
 const [detail,inspect]=useState("");
 useEffect(()=>planReset(undefined),[page,detail,model]);
 const home=page==="Library",changes=page==="Changes",updates=page==="Updates",profiles=page==="Profiles";
 const [tab,setTab]=useState(initialSection||"Overview");
 const [group,groupBy]=useState("All");
 const [stars,favorite]=useState<string[]>(()=>JSON.parse(localStorage.getItem("modvi.favorites")||"[]"));
 useEffect(()=>{const reset=()=>inspect("");window.addEventListener("modvi-index",reset);return()=>window.removeEventListener("modvi-index",reset)},[])
 const [scroll,remember]=useState(0);
 function openMod(id:string,destination="Overview"){
 remember(document.querySelector("main")?.scrollTop||0);inspect(id);setTab(destination);
 document.querySelector("main")?.scrollTo(0,0)
 }
 function back(){
   if(onBack)return onBack();
   inspect("");requestAnimationFrame(()=>{
     document.querySelector("main")?.scrollTo(0,scroll);
     document.querySelector<HTMLButtonElement>('[data-mod="'+CSS.escape(detail)+'"]')?.focus({preventScroll:true})
   })
 }
 useEffect(()=>{
   if(!detail)return;
   document.querySelector<HTMLButtonElement>(".packages .return")?.focus({preventScroll:true});
   const escape=(e:KeyboardEvent)=>{
     if(e.key==="Escape"&&!document.querySelector('dialog[open],[role="dialog"]')&&!e.defaultPrevented)back()
   };
   window.addEventListener("keydown",escape);
   return()=>window.removeEventListener("keydown",escape);
 },[detail]);
 function star(id:string){
 const key=runner+"|"+id;const next=stars.includes(key)?stars.filter(s=>s!==key):[...stars,key];favorite(next);localStorage.setItem("modvi.favorites",JSON.stringify(next))
 }
 useEffect(()=>{inspect(initialMod||"");setEstimate(undefined);notify("");},[page,initialMod])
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
       const mod=model.mods[job.id], current=checks[job.id];
       if(!mod||mod.pin||mod.official||mod.next||!current||typeof current==="string"||
          current.tag_name!==job.tag||!current.assets.some(a=>a.id===job.asset)){
         throw new Error("Queue changed. Clear the queue and review the current releases.");
       }
       notify("Inspecting "+job.name);
       await invoke("manage",{runner,library,action:"stage",id:job.id,arg:{tag:job.tag,asset:job.asset}});
       progress(index+1);
     }
     setQueue([]);await run();notify("Downloads verified. Review staged files before applying.");
   }catch(e){setQueue([]);await run();setError(String(e));notify("Queue stopped. Completed previews are preserved.")}
   finally{setBusy(false)}
 }
 const [tracking,track]=useState(false);
 const [expanded,expand]=useState(false);
 const [source,setSource]=useState<{path:string;mods:Model["mods"]}>();
 async function browse(){
 setBusy(true);setSource(undefined);setError("");
 try{
 const path=await invoke<string|null>("choose_folder",{library:false});
 if(path){
 if(path.toLowerCase()===runner.toLowerCase())throw new Error("Choose a different runner as the source.");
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
 const [catalogChecks,catalogResult]=useState<Record<string,string>>({});
 const [checks,check]=useState<Record<string,Release|string>>({});
 const mods=Object.entries(model.mods);
 const [grouped,groupCollections]=useState(localStorage.getItem("modvi.groupCollections")!=="off");
 const collectionOf=(m:Mod)=>m.official?.manifest?.collection||m.manifest?.collection;
 const repoOf=(m:Mod)=>collectionOf(m)?.repo||"";
 const scope=JSON.stringify([runner,library]);
 const [refreshId,recheck]=useState(0);
 const [lastCheck,checkedAt]=useState("");
 const ready=mods.filter(([id,m])=>{
   const r=checks[id];
   const before=m.manifest?.analysis,after=m.next?.manifest?.analysis;
   const requirements=(a:Manifest["analysis"])=>JSON.stringify([...new Set(a?.evidence?.filter(e=>e.kind==="Required").map(e=>e.name))].sort());
   if(requirements(before)!==requirements(after))return false;
   if(before?.script!==after?.script||before?.plugin!==after?.plugin||String(before?.directories||[])!==String(after?.directories||[]))return false;
   return m.next&&!m.pin&&!m.official&&
     !after?.installers?.length&&before?.requires_vise===after?.requires_vise&&
     Object.keys(m.files).length===Object.keys(m.next.files).length&&Object.keys(m.files).every(f=>f in m.next!.files)&&!model.issues[id]&&m.compatibility!=="Incompatible"&&
     !!r&&typeof r!=="string"&&r.relation==="newer"&&r.tag_name===m.next.source.split(" · ")[1]&&
     r.assets.some(a=>a.name===m.next?.source.split(" · ")[2]);
 }).map(([id])=>id);
 useEffect(()=>{if(localStorage.getItem("modvi.modChecks")==="off")return;const timer=setInterval(()=>recheck(n=>n+1),86400000);return()=>clearInterval(timer)},[]);
 const force=useRef(0);
 useEffect(()=>{let active=true;
 const manual=refreshId!==force.current;force.current=refreshId;
 check({});catalogResult({});checkedAt("");
 if(!refreshId&&localStorage.getItem("modvi.modChecks")==="off"){checkedAt("Automatic checks off");return}
 const catalogs=new Map<string,Promise<Catalog>>();
 const requests=[];for(const [id,m] of mods){
 const part=collectionOf(m);
 if(part&&!m.pin&&!m.official){
   let lookup=catalogs.get(part.repo);
   if(!lookup){
     lookup=invoke<Catalog|null>("collection_catalog",{link:"https://github.com/"+part.repo,runner}).then(c=>{if(!c)throw Error("Collection manifest unavailable");return c});
     catalogs.set(part.repo,lookup)
   }
   requests.push(lookup.then(c=>{
     const label=updateLabel(part,c);
     if(active){
       catalogResult(old=>({...old,[id]:label||"Up to date"}));
       publish(scope,"collection:"+id,label?[{id:label,title:m.name+" · "+label,page:"Updates"}]:[]);
     }
     return {checkedAt:Date.now()}
   }).catch(e=>{if(active)catalogResult(old=>({...old,[id]:"Check failed · "+String(e)}));throw e}));
   continue;
 }
 const upstream=m.official?.source||m.source;if(!upstream.startsWith("https://github.com/")||m.pin)continue;
 const link=upstream.split(" · ")[0].split("/releases")[0];
 requests.push(checkRelease(link,upstream.split(" · ")[1]||"",m.beta,manual)
   .then(r=>{if(active){
    check(c=>({...c,[id]:r}));
    publish(scope,"mod:"+id,r.relation==="newer"?[{id:r.tag_name,page:"Updates",title:m.name+" · "+r.tag_name+(m.official?" upstream":" available")}]:[]);
   }return r})
   .catch(e=>{if(active)check(c=>({...c,[id]:String(e)}));throw e}))
 }
 if(requests.length)void Promise.allSettled(requests).then(results=>{
   if(!active)return;
   const times=results.flatMap(r=>r.status==="fulfilled"?[r.value.checkedAt]:[]);
   checkedAt(times.length!==results.length?"Some checks failed":"Checked since "+new Date(Math.min(...times)).toLocaleString());
 });
 return()=>{active=false};
 },[model,refreshId]);
 const owned=new Set(mods.flatMap(([,m])=>Object.keys(m.files).flatMap(f=>[f,f+".disabled"])));
 const protectedFiles=entries.filter(e=>e.verified!=null);
 const external=entries.filter(e=>!e.owner).map(e=>e.path.split("\\").join("/")).filter(f=>!f.toLowerCase().endsWith(".disabled")&&!f.includes("/.disabled/")&&!owned.has(f.startsWith("plugins/")?":"+f:f.slice(5)));
 const warning=(protectedFiles.length?"Frameworks and publisher installations remain in place. ":"")+(external.length?"Unmanaged files may remain active: "+external.join(", "):"");
 const visible=mods.filter(([id,m])=>{
 const release=checks[id],origin=m.official?.source||m.source;
 if(changes)return !!model.issues[id];
 if(updates&&collectionOf(m)&&!m.official)return !!catalogChecks[id]&&catalogChecks[id]!=="Up to date";
 if(updates)return !!m.next||(!m.pin&&origin.startsWith("https://github.com/")&&(!release||typeof release==="string"||["newer","review"].includes(release.relation)));
 return [m.name,m.source].join(" ").toLowerCase().includes(filter.toLowerCase())&&(group==="All"||(group==="Favorites"&&stars.includes(runner+"|"+id))||(group==="My Forks"&&!!(m.fork||m.official))||(group==="Disabled"&&m.disabled));
 }).sort(([,x],[,y])=>x.name.localeCompare(y.name));
 const local=entries.filter(e=>!e.owner).map(e=>e.path.replace(/\\/g,"/")).filter(f=>f.startsWith("mods/")).map(f=>f.slice(5)).filter(f=>!owned.has(f));
 async function run(action="list",id="",arg:unknown=null,question=""){
 if(question&&!await invoke<boolean>("approve",{question:question+"\nClose the runner and game before continuing."}))return false;
 setBusy(true);setError("");
 try{
 const result=await invoke<Model>("manage",{runner,library,action,id,arg});
 if(action==="list"){
   setModel(result);
   prune(scope,"collection:",Object.entries(result.mods).filter(([,m])=>collectionOf(m)&&!m.pin&&!m.official).map(([id])=>"collection:"+id));
   prune(scope,"mod:",Object.entries(result.mods).filter(([,m])=>!m.pin&&(m.official?.source||m.source).startsWith("https://github.com/")).map(([id])=>"mod:"+id));
   publish(scope,"changes",[
    ...Object.entries(result.issues).map(([id,files])=>({id:JSON.stringify([id,files]),page:"Changes" as const,title:(result.mods[id]?.name||id)+" · "+files.length+" file changes to review"})),
    ...result.interrupted.map(row=>({id:"recover:"+row.id,page:"Changes" as const,title:"Interrupted installation · "+row.source}))
   ]);
 }else {edit(undefined);setEstimate(undefined);if(action==="remove"||action==="resetManaged"){inspect("");onBack?.()}if(action==="adopt"){pick([]);setName("");track(false)}if(action==="migrate"){setSource(undefined);notify("Copied as disabled. Review compatibility in Library before enabling.")}await refresh()}
 return true;
 }catch(e){setError(String(e));return false}finally{setBusy(false)}
 }
 useEffect(()=>{void run()},[revision]);
 if(home&&grouped)visible.sort((a,b)=>repoOf(a[1]).localeCompare(repoOf(b[1])));
 const m=model.mods[detail],id=detail;
 const origin=m&&collectionOf(m);
 const asi=standaloneAsi(m?.manifest);
 const release=checks[id];
 const docProps={runner,library,id,manifest:m?.manifest};
 function eligibleQuick(key:string,mod:Mod,r:Release){
   return r.relation==="newer"&&r.assets.length===1&&!!r.assets[0].digest?.startsWith("sha256:")&&
     !mod.next&&!mod.pin&&!mod.official&&!mod.parked.length&&!model.issues[key]&&
     mod.compatibility!=="Incompatible"&&!collectionOf(mod);
 }
 async function updateOne(key:string,r:Release,asset:Release["assets"][number],quick:boolean){
   const mod=model.mods[key];
   if(busy||!mod||quick&&!eligibleQuick(key,mod,r))return;
   setBusy(true);setError("");notify("");
   try{
     if(quick&&!await invoke<boolean>("approve",{question:"Update "+mod.name+" to "+r.tag_name+" using "+asset.name+"? Close the game and launcher first. This replaces mod code and keeps tracked settings. Changes to the file list require review."}))return;
     notify(quick?"Downloading and verifying "+asset.name+"…":"Preparing preview for "+asset.name+"…");
     const result=await invoke<Model>("manage",{runner,library,id:key,action:quick?"quickUpdate":"stage",arg:{source:mod.source,asset:asset.id,tag:r.tag_name}});
     setQueue(q=>q.filter(job=>job.id!==key));
     setModel(result);
     if(result.mods[key]?.next){
       openMod(key,"Versions");
       notify(quick?"The package changed. Review the staged version before applying it.":"Preview ready. Your installed files are unchanged.");
     }else notify(mod.name+" updated to "+r.tag_name+".");
     await refresh();
   }catch(e){notify("");setError(String(e))}
   finally{setBusy(false)}
 }
 function releaseButtons(key:string,mod:Mod,r:Release,asset:Release["assets"][number]){
   const quick=eligibleQuick(key,mod,r);
   return <div className="releaseActions">
     {quick&&<button className="primary" onClick={()=>updateOne(key,r,asset,true)}>Update now</button>}
     <button className={quick?"":"primary"} disabled={mod.pin||!!model.issues[key]} onClick={()=>updateOne(key,r,asset,false)}>Review first</button>
   </div>
 }
 function status(key:string,mod:Mod){return model.issues[key]?"Review files":mod.disabled?"Disabled":mod.parked.length?"Partial":mod.next?"Update staged":"Deployed"}
 function toggle(id:string,m:Mod){return ( <button disabled={!!model.issues[id]} onClick={()=>run("toggle",id,null,(m.disabled?"Enable ":"Disable ")+m.name+"? "+(model.original&&Object.keys(m.files).some(f=>/^[^/]+\.(dll|asi)$/i.test(f))?"Use VODKA’s .disabled filenames and keep companion files.":"Use file management. Disabled files are stored in your library and removed from the runner.")+" Compatibility: "+(m.compatibility||"Unknown"))}>{m.disabled?"Enable":"Disable"}</button>)}
 function favoriteButton(id:string){
 const on=stars.includes(runner+"|"+id);
 return <button className="favorite" aria-label={on?"Remove favorite":"Favorite mod"} aria-pressed={on} onClick={()=>star(id)}><Star fill={on?"currentColor":"none"}/></button>
 }
 return <section className="packages">
 {editor&&<div className="settingsEdit" role="dialog" aria-label="Edit settings"><aside><h2>{editor.path}</h2><p>Editing {model.mods[editor.id]?.source} · the previous settings are kept for undo.</p>
 <textarea aria-label="Settings text" spellCheck={false} value={editor.text} onChange={e=>edit({...editor,text:e.target.value})}/>
 <div className="actions">
 <button disabled={busy} onClick={()=>edit(undefined)}>Cancel</button>
 {model.mods[editor.id]?.previous_settings?.[editor.path]&&<button disabled={busy} onClick={()=>run("undoConfig",editor.id,editor,"Restore the previous settings?")}>Restore previous</button>}
 <button className="primary" disabled={busy} onClick={()=>run("saveConfig",editor.id,editor,"Save these settings to the selected build?")}>Save settings</button></div>
 {error&&<p role="alert">{error}</p>}</aside></div>}
 {notice&&<p role="status">{notice}</p>}
 {error&&<p role="alert">{error}</p>}
 {busy&&<progress/>}
 <fieldset disabled={busy}>
 {reset?<aside className="workCard"><h2>Review permanent removal</h2><p>{reset.names.join(", ")}</p>
 <p>Removes these managed files, including tracked settings, and clears the last undo point. Shared files still in use, untracked files, archived originals and saved profiles stay. Create a backup in Settings first.</p>
 <div style={{maxHeight:280,overflow:"auto"}}>{reset.files.map(f=><div key={f}><code>{destination(f)}</code></div>)}</div>
 <div className="actions"><button onClick={()=>planReset(undefined)}>Cancel</button>
 <button onClick={()=>run("resetManaged",reset.id,reset.token,"Remove "+reset.names.length+" managed package(s) and their tracked settings? This has no one-click undo.")}>Confirm removal</button></div></aside>:<>
 {error.includes("Recover")&&<button onClick={()=>run("recover","",null,"Restore the previous files?")}>Recover</button>}
 {m?<div className="modPage">
 <button className="return" onClick={back}><ArrowLeft/> Back to {page}</button>
 <div className="modTitle"><Artwork key={id} mod={m} id={runner+id}/><div><small>{status(id,m)} · {m.official?"Personal build":m.manifest?.analysis?.method||"Native mod"}</small><h1>{m.name}</h1><span>{m.source.split(" · ")[1]||"Local version"} · {Object.keys(m.files).length} files</span></div>{favoriteButton(id)}{toggle(id,m)}</div>
 <div className="modTabs" aria-label="Mod sections">{(runnerPanel?[...modSections,"Runners"]:modSections).map(t=><button key={t} aria-pressed={tab===t} onClick={()=>setTab(t)}>{t}</button>)}</div>
 <aside className="tabBody">
 {tab==="Runners"&&runnerPanel}
 {tab==="Dependencies"&&(origin?<aside className="workCard"><h2>Collection requirements</h2><p>VISE · Verify core files and required plugins in Frameworks.</p>{origin.component.requires_prompt_hub&&<p>Requires scripts/lib/prompt_hub.luau and prompt_helpers.luau from VISE.</p>}{origin.component.optional_synergies.length>0&&<p>Optional companions · {origin.component.optional_synergies.join(", ")}</p>}<button onClick={()=>openCollection(origin.repo)}>Check latest requirements</button></aside>:<Dependencies source={m.source} manifest={m.manifest} runner={runner}/>)}
 {tab==="Licenses"&&<Documents {...docProps} kind="license"/>}
 {tab==="Overview"&&<><h2>Installation</h2>
 {origin&&<aside className="workCard"><h3>{origin.repo}</h3><p>{origin.component.summary}</p><small>Collection {origin.pack_version} · {origin.commit.slice(0,10)}</small><button onClick={()=>openCollection(origin.repo)}>Browse collection</button></aside>}
 <dl><dt>Profile</dt><dd>{model.profile||"Default"}</dd><dt>Source</dt><dd>{m.source}</dd>{m.manifest?.analysis?.version&&<><dt>Package version</dt><dd>{m.manifest.analysis.version}</dd></>}<dt>Location</dt><dd>{runner}{origin||m.manifest?.analysis?.directories?.length?"":m.manifest?.analysis?.script?"\\scripts":m.manifest?.analysis?.plugin?"\\plugins":"\\mods"}</dd><dt>Compatibility</dt><dd>{m.compatibility||"Unknown"}</dd></dl>
 {asi&&Object.keys(m.files).length===1&&m.files[asi]&&<div className="workCard"><h3>ASI destination</h3><code>{destination(asi)}</code>
 <p>Review Dependencies first. Close the game and launcher. Moving keeps one copy and preserves this mod’s version history.</p>
 <button disabled={m.disabled||!!m.official||!!m.next||!!model.issues[id]||!!m.parked.length} onClick={()=>{
   const to=asi.startsWith(":plugins/")?"mods":"plugins";
   run("moveAsi",id,{from:asi,to,hash:m.files[asi]},"Move "+destination(asi)+" to "+to+"/"+asi.split("/").pop()+"? Close the game and launcher first.")
 }}>Move to {asi.startsWith(":plugins/")?"mods · ViceHook / native":"plugins · VISE"}</button></div>}
 <Documents {...docProps} kind="readme"/>
 {m.next&&<button onClick={()=>setTab("Versions")}>Review staged update</button>}
 {m.fork&&<button onClick={()=>setTab("Personal builds")}><GitFork/> Linked personal build</button>}
  {model.issues[id]&&<div className="warn">{model.issues[id].map(f=><code key={f}>{f}</code>)}
 <div className="actions"><button onClick={()=>run("sync",id,null,"Accept the files currently on disk?")}>Adopt edits</button>
 <button onClick={()=>run("restore",id,null,"Restore backed up files over external changes?")}>Restore files</button></div></div>}
 {!model.issues[id]&&<p>Managed files match the saved setup. In-game loading is unverified.</p>}
 </>}
 {tab==="Release notes"&&origin&&<aside className="workCard"><h2>{origin.component.version} · {origin.repo}</h2><p>{origin.component.summary}</p><code>{origin.commit}</code><button onClick={()=>setTab("Versions")}>Review versions</button></aside>}
 {tab==="Release notes"&&!origin&&<><h2>Release notes</h2><Documents {...docProps} kind="changes"/>{typeof release==="string"?<p>{release}</p>:release?<><h3>{release.tag_name}</h3><p className="notes">{release.body||"The author did not include release notes."}</p><button onClick={()=>setTab("Versions")}>Review versions <ChevronRight/></button></>:<p>{m.pin?"Automatic checks are paused for this pinned version.":m.next?"An update is staged. Review it in Versions.":m.source.startsWith("https://github.com/")?m.pin?"Version pinned":lastCheck==="Automatic checks off"?"Use Check mods and VISE in Updates.":"Checking GitHub…":"No GitHub release is linked to this build."}</p>}</>}
 {tab==="Files"&&<><Archive key={id} {...docProps} refresh={refresh}/><h2 style={{marginTop:24}}>Managed files · {Object.keys(m.files).length}</h2><p>{runner}{origin||m.manifest?.analysis?.directories?.length?"":m.manifest?.analysis?.script?"\\scripts":m.manifest?.analysis?.plugin?"\\plugins":"\\mods"}</p>{Object.keys(m.files).map(f=><div className="fileRow" key={f}><FileText/><code>{origin||m.manifest?.analysis?.directories?.length?destination(f):f.replace(/^:(plugins|scripts)\//,"")}{((m.disabled&&m.native)||m.parked.includes(f))&&/^[^/]+\.(dll|asi)$/i.test(f)?".disabled":""}</code><small>{m.disabled&&!m.native?"Library only":model.issues[id]?.some(v=>v.endsWith(" · "+f))?"Review":"Tracked"}</small></div>)}</>}
 {tab==="Settings"&&<><h2>Configuration</h2>
  <div className="actions">{Object.keys(m.files).filter(f=>/\.(ini|cfg|json|toml|yaml|yml|xml)$/i.test(f)).map(f=><button key={f} disabled={!!model.issues[id]} onClick={()=>openSettings(id,f)}>Edit {destination(f)}</button>)}</div>
 <label>My compatibility rating for this runner <select value={m.compatibility||"Unknown"} onChange={e=>run("compatibility",id,e.target.value)}>{["Unknown","Working","Incompatible"].map(status=><option key={status}>{status}</option>)}</select></label>
 {!Object.keys(m.files).some(f=>/\.(ini|cfg|json|toml|yaml|yml|xml)$/i.test(f))&&<p>No editable settings files detected.</p>}
 <h4>Artwork</h4><Artwork mod={m} id={runner+id} editable/>
 <div className="danger">
  <div className="actions">
 <button onClick={()=>run("remove",id,null,"Remove "+m.name+"? Keep deployed configuration files and replace the previous undo point.")}>Uninstall · keep settings</button><button onClick={()=>reviewReset(id)}>Remove with settings…</button></div>
 </div></>}
 {tab==="Versions"&&<><h2>Version management</h2>
  <div className="actions">
 <button onClick={()=>run("pin",id)}>{m.pin?"Unpin":"Pin version"}</button>
 {!origin&&<button onClick={()=>run("beta",id)}>{m.beta?"Include prereleases":"Stable releases"}</button>}
 <label>Versions to keep <select value={m.retain||3} onChange={e=>run("retain",id,Number(e.target.value),"Change retention? Review cleanup separately in Changes.")}>{[1,2,3,5,10,20].map(n=><option key={n}>{n}</option>)}</select></label></div>
  {origin&&<aside className="workCard"><h3>{origin.repo}</h3><p>{m.pin?"Pinned":m.official?"Personal build active":catalogChecks[id]||"Check the collection for updates"}</p><code>{origin.commit}</code><button onClick={()=>openCollection(origin.repo)}>Review collection</button></aside>}
  {checks[id]&&(()=>{const r=checks[id];if(typeof r==="string")return <p>{r}</p>;
 if(m.next)return null;if(r.relation==="current"||r.relation==="older")return <small>{labelFor(r)} · {r.tag_name}</small>;
 return <details open><summary>Upstream release · {r.tag_name}</summary>
 {r.relation==="review"&&<p className="warn">Version order unknown. Compare the installed tag and release notes before downloading.</p>}
 {!r.assets.length&&<p>No ZIP within the 256 MiB limit. Review the author’s installation instructions.</p>}
 {m.compatibility==="Incompatible"&&<p className="warn">Marked incompatible with this runner. Excluded from batch updates.</p>}<button onClick={()=>setTab("Release notes")}>Read release notes</button>
 {m.official?<p>Restore original to update from upstream.</p>:r.assets.map(a=><div className="versionAsset" key={a.id}>
 <span>{a.name}</span>{releaseButtons(id,m,r,a)}
 <button className="queueOption" disabled={m.pin||!!model.issues[id]} onClick={()=>{setQueue(q=>[...q.filter(j=>j.id!==id),{id,asset:a.id,tag:r.tag_name,name:a.name}]);notify("Added to download queue")}}>Add to queue</button></div>)}</details>})()}
 {m.next?.manifest?.folder&&<><Dependencies source={m.next.source} manifest={m.next.manifest} runner={runner}/><Deployment manifest={m.next.manifest}/></>}
 {m.next&&<><details open><summary>Staged · {m.next.source}</summary>
 {Array.from(new Set([...Object.keys(m.files),...Object.keys(m.next.files)])).map(f=><code key={f}>{!m.files[f]?"+ ":/\.(ini|cfg|json|toml|yaml|yml|xml)$/i.test(f)?"Keep ":!m.next!.files[f]?"Remove ":m.files[f]===m.next!.files[f]?"Same ":"Replace "}{destination(f)}</code>)}</details>
 <div className="actions"><button className="primary" disabled={m.pin} onClick={()=>run("upgrade",id,[id],(m.compatibility==="Incompatible"?"Marked incompatible. ":"")+"Apply "+m.next?.source+" and keep current settings?")}>Apply update</button><button onClick={()=>run("cancel",id)}>Discard</button></div></>}
 <h4>Rollback history</h4>
  {!m.official&&m.history.map((v,i)=><button key={i} disabled={m.pin} onClick={()=>run("rollback",id,i,"Return to "+v.source+"?")}>Restore {v.source}{!v.manifest?.folder?" · legacy layout":""}</button>)}
 {!m.history.length&&<small>No older official versions saved.</small>}
 {m.official&&<small>Restore the original to manage official versions.</small>}
 </>}
 {tab==="Personal builds"&&<><h2>Personal builds</h2>
  {m.builds.filter(b=>b.manifest?.collection&&b.source!==m.source).map(b=><button key={b.source} disabled={m.pin} onClick={()=>run("switchBuild",id,b.source,"Switch to the collection variant and retain the original?")}>Use {b.manifest?.collection?.component.name} · {b.manifest?.collection?.component.version}</button>)}
 <p>Choose only your packaged output. Linking makes a preview copy.{origin&&" Include only this component’s runtime files with the original relative paths."}</p>
 <button onClick={async()=>{try{const path=await invoke<string|null>("build_folder");if(path)await run("linkDev",id,path)}catch(e){setError(String(e))}}}>Link folder</button>
 {m.fork&&<><code>{m.dev}</code><button onClick={()=>run("linkDev",id,m.dev)}>Refresh preview</button>
 {Object.entries(m.fork.files).map(([f,h])=><code key={f}>{m.files[f]===h?"Same":m.files[f]?"Changed":"New"} · {f}</code>)}
 <p>{m.fork.source}</p><button disabled={m.pin} onClick={()=>run("switchBuild",id,"fork","Use this trusted personal build with its own settings?")}>Use personal build</button>
 {m.builds.filter(b=>!b.manifest?.collection&&b.source!==m.fork?.source&&b.source!==m.source).map(b=><button key={b.source} disabled={m.pin} onClick={()=>run("switchBuild",id,b.source,"Restore this personal build and its settings?")}>Restore {b.source}</button>)}</>}
 {m.official&&<button onClick={()=>run("switchBuild",id,"official","Restore the original package?")}>Restore original</button>}</>}
 </aside></div>:<>
 <div className="line"><h1>{page}</h1><button onClick={()=>void refresh()}><RefreshCw/> Rescan</button></div>
 {home&&<>
  <div className="banner"><div className="eyebrow">ACTIVE SETUP</div><h1>{model.profile||"Default"}</h1>
 <div>{mods.length} managed · {mods.filter(([,m])=>!m.disabled).length} deployed · {Object.keys(model.issues).length} need review</div></div>
 {mods.some(([,m])=>repoOf(m))&&<div className="line"><button aria-pressed={grouped} onClick={()=>{groupCollections(!grouped);localStorage.setItem("modvi.groupCollections",grouped?"off":"on")}}>Group by collection</button></div>}
 <div className="libraryBar"><label><Search/><input type="search" placeholder="Search mods" aria-label="Search mods" value={filter} onChange={e=>find(e.target.value)}/></label>
 <div className="segment">{["All","Favorites","My Forks","Disabled"].map(v=><button key={v} aria-pressed={group===v} onClick={()=>groupBy(v)}>{v}</button>)}</div>
 <div className="segment">{[List,LayoutGrid,Table2].map((Icon,i)=>{const v=["List","Grid","Table"][i];return <button key={v} title={v} aria-label={v} aria-pressed={view===v} onClick={()=>{setView(v);localStorage.setItem("modvi.packageView",v)}}><Icon/></button>})}</div></div>
  {model.undo&&<button onClick={()=>run("undo","",null,"Restore the last removed package?")}>Undo last removal</button>}
 </>}
  {model.interrupted.map(row=><aside key={row.id} className="warn"><h2>Interrupted installation</h2><p>{row.source}</p>{row.lines.map(line=><code key={line}>{line}</code>)}<button disabled={busy} onClick={()=>run("recoverInstall",row.id,row.token,"Remove only matching new files and close this incomplete record? Modified and pre-existing files will remain.")}>Recover installation</button></aside>)}
 {(profiles||model.profile==="Vanilla")&&warning&&<p className="warn">{warning}</p>}
  {updates&&<>
 <Frameworks runner={runner} updates refreshId={refreshId}/>
 <div className="line"><h2>Mods</h2><button disabled={busy} onClick={()=>recheck(n=>n+1)}><RefreshCw/> Check mods and VISE</button></div>
 <p>{lastCheck&&lastCheck+" · "}Update now verifies the download and keeps your settings. Review first lets you compare files before applying.</p>
 </>}
  {(updates||(home&&group==="All"))&&<ExternalSetups library={library} runner={runner} revision={revision} updates={updates} filter={updates?"":filter} refreshId={refreshId}/>}
  {updates&&ready.length>1&&<button className="primary" onClick={()=>run("upgrade","",ready,"Apply staged updates for "+ready.map(k=>model.mods[k].name).join(", ")+"?")}>Apply eligible staged updates ({ready.length})</button>}
  {profiles&&<aside className="workCard"><div className="cardTop"><span className="workIcon"><Layers/></span><div><small>ACTIVE PROFILE</small><h2>{model.profile||"Current setup"}</h2></div><button onClick={()=>transfer("")}>Export current</button></div>
 <p>Snapshots keep versions, settings and enabled mods. Exported JSON needs the original library.</p>
 <div className="actions"><input aria-label="New profile name" placeholder="New profile name" value={profile} onChange={e=>setProfile(e.target.value)}/>
 <button className="primary" disabled={!profile} onClick={()=>run("snapshot",profile)}><Plus/>Save snapshot</button>
 <button disabled={!profile} onClick={()=>transfer()}>Import JSON</button>
 </div>
 {["Vanilla",...Object.keys(model.profiles)].map(n=><div key={n} className="savedSetup"><div><b>{n}</b><small>{n==="Vanilla"?"Disable managed mods only":Object.values(model.profiles[n]).filter(m=>!m.disabled).length+" enabled · "+Object.keys(model.profiles[n]).length+(Object.keys(model.profiles[n]).length===1?" mod":" mods")}</small></div>
 <button onClick={()=>run("switch",n,null,"Apply "+n+" and save this setup as Previous? "+(n==="Vanilla"?warning:""))}>Apply</button>
 {n!=="Vanilla"&&<><button disabled={!profile} onClick={()=>run("duplicate",profile,n)}>Duplicate</button>
 <button onClick={()=>transfer(n)}>Export</button>
 <button onClick={()=>run("deleteProfile",n,null,"Delete saved profile "+n+"?")}>Delete</button></>}</div>)}</aside>}
  {profiles&&<aside className="workCard">
 <div className="cardTop"><span className="workIcon"><ArrowRightLeft/></span><div><div className="cardTitle"><h2>Copy from another runner</h2><small className="pill">Experimental</small></div>
 <p>Bring over a saved mod and its settings. The copy starts disabled.</p></div>
 <button onClick={browse}><FolderOpen/>{source?"Change source":"Choose source runner"}</button></div>
 {source&&<><div className="route"><div><small>FROM</small><code>{source.path}</code></div><ChevronRight/><div><small>TO</small><code>{runner}</code></div></div>
 {!Object.keys(source.mods).length&&<p>No managed mods found in this library for the selected runner.</p>}
 {Object.entries(source.mods).map(([id,m])=><div key={id} className="savedSetup"><div><b>{m.name}</b><small>{m.source.split(" · ")[1]||"Local"} · {Object.keys(m.files).length} files</small></div><button onClick={()=>run("migrate",id,source.path,"Copy saved "+m.name+" to this runner as disabled?")}>Copy mod</button></div>)}
 <button onClick={()=>setSource(undefined)}>Cancel</button></>}
 </aside>}
 {!profiles&&<div className={"shelf "+(home?view:"List")}>
 {home&&view==="Table"&&<div className="tableHeading"><span>Mod</span><span>Version</span><span>Status</span></div>}
 {visible.map(([key,mod],index)=>{
 const result=checks[key],source=mod.source.split(" · "),version=source[1]||"Local";
 const newer=home&&result&&typeof result!=="string"&&result.relation==="newer"&&!mod.pin&&!model.issues[key]&&!mod.next;
 const catalogChange=catalogChecks[key]&&catalogChecks[key]!=="Up to date";
 const state=catalogChange&&!model.issues[key]?catalogChecks[key].startsWith("Check failed")?"Check failed":"Review collection":updates?(mod.next?"Staged":typeof result==="string"?"Check failed":result?(mod.official?"Upstream · ":"")+labelFor(result):lastCheck==="Automatic checks off"?"Not checked":"Checking…"):newer?(mod.official?"Upstream update":mod.disabled?"Disabled · Update":"Update available"):status(key,mod);
 const part=collectionOf(mod);
 return <Fragment key={key}>
 {home&&grouped&&part&&(index===0||repoOf(visible[index-1][1])!==part.repo)&&<div className="collectionHead">
 <div><small className="eyebrow">COLLECTION</small><h3>{part.repo}</h3></div>
 <small>{mods.filter(([,m])=>repoOf(m)===part.repo).length} installed · {part.total} at import</small>
 <button onClick={()=>openCollection(part.repo)}>Browse collection <ChevronRight/></button></div>}
 <article className="mini">
 <button className="openMod" data-mod={key} aria-label={"Open "+mod.name} onClick={()=>openMod(key,updates||newer||catalogChange?"Versions":group==="My Forks"&&home?"Personal builds":"Overview")}>
 {(!home||view!=="Table")&&<Artwork mod={mod} id={runner+key}/>}
 <span className="miniName"><strong title={mod.name}>{mod.name}</strong><small>{changes?model.issues[key].length+" file discrepancies":updates?"Installed · "+version:mod.official?"Personal build":part?part.repo:source[0].startsWith("https://github.com/")?source[0].split("/")[3]:"Local package"}</small></span>
 {home&&<span className="miniVersion">{version}</span>}
 <span className={"pill "+(state==="Deployed"?"ok":newer||catalogChange||model.issues[key]?"attention":"")}>{state}</span>
 {!home&&<ChevronRight/>}</button>
 {updates&&!part&&!mod.official&&<div className="rowUpdate">
 {mod.next?<>
 {ready.includes(key)&&<button className="primary" onClick={()=>run("upgrade",key,[key],"Apply the staged update for "+mod.name+" and keep current settings?")}>Apply update</button>}
 <button onClick={()=>openMod(key,"Versions")}>Review staged</button></>:
 result&&typeof result!=="string"&&result.relation==="newer"&&result.assets.length===1&&!model.issues[key]?releaseButtons(key,mod,result,result.assets[0]):
 <button onClick={()=>openMod(key,"Versions")}>Review options</button>}
 </div>}
 {home&&<div className="miniActions">{favoriteButton(key)}{toggle(key,mod)}</div>}
 </article></Fragment>})}</div>}
 {!visible.length&&!busy&&!profiles&&<aside className={changes?"cleanState":""}>{changes?<><CheckCircle2/>No managed file changes to review.</>:updates?"No pending managed mod releases for these channels.":filter?"No mods match this search.":group==="My Forks"?"Open a mod and select Personal builds to link your first build.":group!=="All"?"No mods in this filter.":"Choose Add mod to import a package. Track existing files in Changes."}</aside>}
 {changes&&<>
 <aside className="workCard"><div className="cardTop"><span className="workIcon"><HardDrive/></span><div><h2>Clean start</h2><p>Remove managed mods and their settings. Frameworks, publisher installations and unknown files stay in place.</p></div><button disabled={!mods.length} onClick={()=>reviewReset("")}>Review removal</button></div>
 {protectedFiles.some(e=>e.verified===false)&&<p className="warn">Some protected files differ from their installation records. Check Inventory before proceeding.</p>}
 {external.length>0&&<details><summary>{external.length} untracked files · excluded from removal</summary>{external.map(f=><div key={f}><code>{f}</code></div>)}</details>}</aside>
  {local.length>0&&<aside className="workCard"><div className="cardTop"><span className="workIcon"><PackageCheck/></span><div><h2>Untracked files</h2><p>{local.length} files found in the mods folder.</p></div><button aria-expanded={tracking} onClick={()=>track(!tracking)}>{tracking?"Close":"Track existing files"}<ChevronDown/></button></div>{tracking&&<>
 <p>Only select files owned by this package. Tracking allows ModVI to remove these files.</p>
 <input placeholder="Package name" value={name} onChange={e=>setName(e.target.value)}/>
 {local.map(f=><label key={f}><input type="checkbox" checked={selected.includes(f)} onChange={e=>pick(e.target.checked?[...selected,f]:selected.filter(x=>x!==f))}/>{f}</label>)}
 <button disabled={!name.trim()||!selected.length} onClick={()=>run("adopt",name,selected)}>Track selected files</button></>}</aside>}
  <aside className="workCard activityCard"><div className="cardTop"><span className="workIcon"><Activity/></span><div><h2>Activity</h2><p>Recent changes to this runner</p></div><span className="pill">{model.activity.length} {model.activity.length===1?"event":"events"}</span></div>
 {model.activity.slice(0,expanded?80:5).map((event,index)=><EventRow key={index} {...event}/>)}
 {!model.activity.length&&<p>Install or manage a mod to see its history here.</p>}
 {model.activity.length>5&&<button className="moreEvents" onClick={()=>expand(!expanded)}>{expanded?"Show recent only":"View all activity"}<ChevronDown/></button>}
 </aside>
  <aside className="workCard"><div className="cardTop"><span className="workIcon"><HardDrive/></span><div><h2>Library storage</h2><p>Review unused data before cleanup. Profiles, exports, recovery files and personal builds stay protected.</p></div>
 <button disabled={busy} onClick={calculate}>Estimate cleanup</button></div>
 {estimate&&<><p>{estimate.count} rollback entries · {estimate.blobs} unused files · {estimate.bytes.toLocaleString()} bytes reusable inside SQLite</p>
 <button disabled={busy||!(estimate.count||estimate.blobs)} onClick={()=>run("clean","",estimate.token,"Remove the reviewed rollback entries and unused data? This cannot be undone.")}>Approve cleanup</button></>}</aside>
 </>}
 </>}
  {queue.length>0&&<aside><h2>Download queue</h2>{queue.map(j=><p key={j.id}>{j.name}</p>)}<progress value={completed} max={queue.length}/><div className="actions"><button disabled={busy} onClick={processQueue}>Download for review</button><button disabled={busy} onClick={()=>setQueue([])}>Clear</button></div></aside>}
 </>}</fieldset></section>
}
export function Artwork({mod,id,editable=false}:{mod:Pick<Mod,"name"|"source"|"official">;id:string;editable?:boolean}){
 const key="modvi.art."+id;
 const [custom,setArt]=useState(localStorage.getItem(key)||"");
 const [failed,fail]=useState(false);
 const [problem,warn]=useState("");
 const match=(mod.official?.source||mod.source).match(/^https:\/\/github\.com\/([\w.-]+)\/([\w.-]+)/);
 const auto=match&&localStorage.getItem("modvi.art")!=="off"?"https://opengraph.githubassets.com/1/"+match[1]+"/"+match[2]:"";
 useEffect(()=>{const sync=()=>{setArt(localStorage.getItem(key)||"");fail(false)};window.addEventListener("modvi-art",sync);return()=>window.removeEventListener("modvi-art",sync)},[key]);
 function save(data:string){try{localStorage.setItem(key,data);window.dispatchEvent(new Event("modvi-art"));setArt(data);fail(false);warn("")}catch{warn("Artwork storage full.")}}
 return <div className="cover">
 {(custom||auto)&&!failed?<img alt="" src={custom||auto} onError={()=>fail(true)}/>:<div className="art ocean">{mod.name.slice(0,2).toUpperCase()}</div>}
 {editable&&<><label>Choose art<input type="file" accept="image/png,image/jpeg,image/webp" onChange={e=>{
 const file=e.target.files?.[0];if(!file)return;
 if(file.size>500000||!["image/png","image/jpeg","image/webp"].includes(file.type)){warn("Use PNG, JPEG or WebP under 500 KB.");return}
 const reader=new FileReader();reader.onload=()=>save(String(reader.result));reader.readAsDataURL(file)
 }}/></label>
 {custom&&<button onClick={()=>save("")}>Reset</button>}{problem&&<small>{problem}</small>}
 </>}
 </div>
}
const actions:Record<string,string>={organize:"Package organized",beta:"Release channel changed",pin:"Version pin changed",toggle:"Deployment changed",remove:"Mod removed",sync:"External edits accepted",restore:"Files restored",adopt:"Files tracked",stage:"Update staged",upgrade:"Update applied",cancel:"Update discarded",switch:"Profile applied",duplicate:"Profile duplicated",deleteProfile:"Profile deleted",snapshot:"Snapshot saved",compatibility:"Compatibility updated",saveConfig:"Settings saved",undoConfig:"Settings restored",rollback:"Version restored",linkDev:"Personal build linked",switchBuild:"Build switched",migrate:"Copied from another runner",retain:"Retention changed",undo:"Removal undone",import:"Profile imported",recover:"Deployment recovered"};
function EventRow({text,time}:{text:string;time:number}){
 const [action,...rest]=text.split(" · ");
 const install=text.startsWith("Installed ");
 const title=install?"Installed":actions[action]||action;
 const detail=install?text.slice(10):rest.join(" · ");
 const Icon=install?PackageCheck:["beta","pin","retain","saveConfig","compatibility"].includes(action)?SlidersHorizontal:History;
 const date=time?new Date(time*1000):null;
 return <div className="eventLine"><span><Icon/></span><div><strong>{detail||title}</strong>{detail&&<small>{title}</small>}</div>{date?<time dateTime={date.toISOString()} title={date.toLocaleString()}>{date.toLocaleDateString(undefined,{month:"short",day:"numeric",year:"numeric"})}<small>{date.toLocaleTimeString(undefined,{hour:"numeric",minute:"2-digit"})}</small></time>:<small>Time unavailable</small>}</div>
}
