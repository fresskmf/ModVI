import SharedLibrary from "./SharedLibrary";
import {useRunners} from "./Runners";
import {Guide,useInbox} from "./Inbox";
import {publish} from "./notices";
import {BookOpen} from "lucide-react";
import { useAppUpdates } from "./AppUpdates";
import {getCurrentWebview} from "@tauri-apps/api/webview";
import LogicalInventory from "./LogicalInventory";
import Packages from "./Packages";
import SettingsPage from "./SettingsPage";
import "./Preferences.css";
import Frameworks,{TequilaFrameworks} from "./Frameworks";
import AddMod,{githubSource} from "./AddMod";
import metadata from "../package.json";
import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Boxes, FileSearch, Stethoscope, Download, Puzzle, Layers, History, Library, PanelLeft, Settings, Search, FolderOpen, RefreshCw, ArrowLeft, LayoutGrid, List, Table2, ArrowUpRight, Box, X, Star, ChevronRight } from "lucide-react";
import "./App.css";
import "./Polish.css";

type Entry = {framework?:boolean;verified?:boolean|null;owner?:string|null;path:string;kind:string;size:number;name?:string;version?:string;art?:string};
const samples:Entry[]=[
 {path:"plugins/example.asi",kind:"VISE plugin",name:"Example plugin",version:"1.0.0",art:"pink",size:0},
 {path:"mods/phonemod-v7.dll + casino.dll",kind:"Native mod",name:"VC Network",version:"1.4.1",art:"ocean",size:0},
 {path:"VISE",kind:"Framework",name:"VISE",version:"0.9.10",art:"violet",size:0}
];
function owner(e:Entry){
 if(e.owner)return e.owner+(e.verified===false?" · Review changes":"");
 return "Untracked"
}
const label=(e:Entry)=>e.name??e.path.split(/[\\/]/).pop()!;
const bytes=(n:number)=>n>1048576?(n/1048576).toFixed(1)+" MB":n.toLocaleString()+" bytes";
function Art({item}:{item:Entry}){return <div className={"art "+(item.art||"plain")}>{item.art?item.art==="pink"?"M":item.art==="ocean"?"VC":"VI":<Box/>}</div>}
function pref(key:string){return localStorage.getItem("modvi."+key)??localStorage.getItem("sidelane."+key)??""}
function save(key:string,value:string){localStorage.setItem("modvi."+key,value)}
export default function App(){
 const appUpdates=useAppUpdates();
 const [showUpdater,openUpdater]=useState(false);
 useEffect(()=>{document.body.classList.toggle("still",pref("motion")==="off")},[]);
 const [runner,setRunner]=useState(pref("runner")), [library,setLibrary]=useState(pref("library"));
 const [entries,setEntries]=useState<Entry[]>([]), [error,setError]=useState(""), [busy,setBusy]=useState(false);
 const [view,setView]=useState(pref("view")||"List"), [compact,setCompact]=useState(pref("compact")==="true");
 const [page,setPage]=useState(()=>runner||library||pref("setupSeen")||!isTauri()?"Library":"Setup"), [query,setQuery]=useState(""),[selected,select]=useState(""),[full,setFull]=useState(false);
 const [stars,setStars]=useState<string[]>(()=>JSON.parse(pref("stars")||"[]"));
 const [setupRepo,setRepo]=useState("");
 const [adding,setAdding]=useState(false); const demo=!runner;
 const [report,setReport]=useState("");
 const runners=useRunners(runner,(path,inventory)=>{
   connect(false,path);setEntries([]);setReport("");setDrop(undefined);setRepo("");setAdding(false);
   if(page!=="Setup")navigate(!library?"Inventory":"Library");chooseScope(inventory?"all":path);
 });
 const runnerLabel=runners.label;
 const locked=!!runners.locked;
 const [scope,scopeTo]=useState(""),[initialMod,startMod]=useState("");
 const hasShared=!!library&&runners.ready&&(runners.saved.length>1||locked);
 const tequila=runners.ready&&runners.active?.name==="Tequila"&&!runners.active.offline&&!runners.active.review;
 const blockImport=locked&&!tequila;
 const filter=runners.saved.some(r=>r.path===scope)?scope:"";
 const shared=hasShared&&page==="Library"&&(locked||filter!==runner||!filter);
 const filterName=(path:string)=>{const r=runners.saved.find(x=>x.path===path);return r?.alias||r?.name||"Runner"};
 const chooseScope=(next:string,id="")=>{startMod(id);scopeTo(next)};
 useEffect(()=>{
   const review=(e:Event)=>{const url=(e as CustomEvent<string>).detail;if(blockImport||!url||!runner||!library)return;setRepo(url);setAdding(true)};
   window.addEventListener("modvi-setup",review);return()=>window.removeEventListener("modvi-setup",review);
 },[runner,library,blockImport]);

 useEffect(()=>{document.documentElement.style.setProperty("--a",runners.active?.name==="Tequila"?"#ffd185":runners.active?.name==="LARP"?"#ffba72":runners.active?.name==="VODKA Continued"?"#bcafff":"#55e7cb")},[runners.active?.name]);
 async function inspect(doctor:boolean){
 setBusy(true);setReport("");
 try{setReport(await invoke<string>("keystone",{doctor}))}catch(e){setReport(String(e))}finally{setBusy(false)}
 }
 const [drop,setDrop]=useState<{path:string}>();
 useEffect(()=>{
   function paste(event:ClipboardEvent){
    if(blockImport||adding||!runner||!library||document.querySelector("dialog[open]")||(event.target instanceof HTMLElement&&event.target.closest("input,textarea,[contenteditable]")))return;
    const url=event.clipboardData?.getData("text/plain").trim();
    if(!url||!githubSource(url))return;
    event.preventDefault();setRepo(url);setAdding(true)
   }
   window.addEventListener("paste",paste);
   return()=>window.removeEventListener("paste",paste)
 },[adding,runner,library,blockImport]);
 useEffect(()=>{if(!isTauri())return;const off=getCurrentWebview().onDragDropEvent(({payload})=>{
 if(payload.type!=="drop")return;
 if(runners.open&&payload.paths.length===1){void runners.inspect(payload.paths[0]);return}
 if(!adding&&!document.querySelector("dialog[open]")&&document.querySelector(".buildPanel")){
   window.dispatchEvent(new CustomEvent("modvi-build-drop",{detail:payload.paths}));return
 }
 if(blockImport||(!adding&&document.querySelector("dialog[open]")))return;
 if(!runner||!library||payload.paths.length!==1){setError("Set up both folders and drop one package at a time.");return}
 setDrop({path:payload.paths[0]});setAdding(true)
 });return()=>{void off.then(fn=>fn())}},[runner,library,adding,blockImport,runners.open]); const [revision,bump]=useState(0);
 const key=(e:Entry)=>JSON.stringify([runner,e.path]);
 const marked=(e:Entry)=>stars.includes(key(e));
 const [logical,group]=useState(pref("inventoryMode")==="logical");
 const grouped=!locked&&page==="Inventory"&&logical&&!!runner&&!!library;
 const all=demo&&!isTauri()?samples:entries;
 const rows=all.filter(e=>(page!=="Favorites"||marked(e))&&[label(e),e.kind,e.path,owner(e)].join(" ").toLowerCase().includes(query.toLowerCase()));
 const item=rows.find(e=>e.path===selected)??rows[0];
 const navigate=(p:string)=>{startMod("");if(p==="Library")scopeTo("");if(page==="Setup"&&p!=="Setup")save("setupSeen","yes");if(p===page)window.dispatchEvent(new Event("modvi-index"));document.querySelector("main")?.scrollTo(0,0);setPage(p);setQuery("");setFull(false);select("")};
 useEffect(()=>{
   let active=true;
   setEntries([]);setError("");setBusy(!!runner);
   if(runner&&runners.ready)loadEntries().then(r=>{if(active)scanned(r)}).catch(e=>{if(active)setError(String(e))}).finally(()=>{if(active)setBusy(false)});
   return ()=>{active=false};
 },[runner,library,locked,runners.ready]);
 function loadEntries(){return locked?invoke<Entry[]>("runner_inventory",{runner}):invoke<Entry[]>("inventory",{runner,library:library||null})}
 function connect(isLib:boolean,path:string){
   save(isLib?"library":"runner",path);
   if(isLib)setLibrary(path);else setRunner(path);
 }
 async function choose(isLib:boolean){
   if(!isLib){runners.show(true);return}
   if(!isTauri()){setError("Folder selection is available in the ModVI desktop app.");return}
   setBusy(true);setError("");
   try{
    const path=await invoke<string|null>("choose_folder",{library:isLib});
    if(path)connect(isLib,path)
   }catch(e){setError(String(e))}finally{setBusy(false)}
 }
 function scanned(files:Entry[]){
   setEntries(files);
   publish(runner,"protected",files.filter(e=>e.verified===false).map(e=>({id:e.path,page:"Inventory",title:"Review "+e.owner+" · "+e.path})));
 }
 async function refresh(){bump(v=>v+1);
   setBusy(true);setError("");
   try{scanned(await loadEntries())}
   catch(e){setError(String(e));setEntries([])}finally{setBusy(false)}
 }
 function star(e:Entry){const next=marked(e)?stars.filter(s=>s!==key(e)):[...stars,key(e)];setStars(next);save("stars",JSON.stringify(next));if(page==="Favorites")setFull(false)}
 useEffect(()=>{
   function shortcut(e:KeyboardEvent){
     if(adding||document.querySelector('[role="dialog"]'))return;
     if(e.ctrlKey&&e.key.toLowerCase()==="f"){
       const field=document.querySelector<HTMLInputElement>('main input[type="search"]');
       if(field){e.preventDefault();field.focus();field.select()}
     }
   }
   window.addEventListener("keydown",shortcut);
   return()=>window.removeEventListener("keydown",shortcut);
 },[adding]);
 const inbox=useInbox(runner&&library?JSON.stringify([runner,library]):"",runner,navigate);
 function nav(p:string,icon:React.ReactNode){return <button title={p} aria-label={p} aria-current={page===p?"page":undefined} onClick={()=>navigate(p)}>{icon}<span>{p}</span>{inbox.count(p)>0&&<b className="badge" aria-label={inbox.count(p)+" unread"}>{inbox.count(p)}</b>}</button>}
 function reveal(entry:Entry,withLabel=false){
 return <button className="reveal" title="Open containing folder in File Explorer" aria-label={"Open folder for "+label(entry)} onClick={async()=>{setError("");try{await invoke("open_inventory_folder",{runner,path:entry.path})}catch(e){setError(String(e))}}}><FolderOpen/>{withLabel&&"Open folder"}</button>
 }
 const panel=item&&<aside>
   {full&&<button onClick={()=>setFull(false)}><ArrowLeft/> Back to {page.toLowerCase()}</button>}
   <Art item={item}/><div className="line"><h2>{label(item)}</h2><button aria-label="Favorite" aria-pressed={marked(item)} onClick={()=>star(item)}><Star fill={marked(item)?"currentColor":"none"}/></button></div>
   <p>{item.kind}</p>
   {!demo&&<div className="ownerCard"><small>{item.framework?"Managed by":item.verified!=null?"Publisher setup":item.owner?"Managed by":"File association"}</small><strong>{owner(item)}</strong>
   {item.verified!=null&&<p>{item.verified?"Verified against installation record":"File differs from installation record or cannot be read"}</p>}
   {item.framework&&<button onClick={()=>navigate("Frameworks")}>View Frameworks</button>}</div>}
   <dl><dt>Runner</dt><dd>{runnerLabel}</dd><dt>{demo?"Version":"Size"}</dt><dd>{item.version??bytes(item.size)}</dd><dt>Source</dt><dd>{demo?"Sample data":"Local scan"}</dd></dl>
   <h4>Location</h4><code>{item.path}</code>{!demo&&reveal(item,true)}
   {full?<><h4>Verification</h4><p>{demo?"This example is independent of your installed files.":"File detected. Activation, package version and in-game loading have not been verified."}</p>{runner&&<code>{runner}</code>}</>:<button className="wide" onClick={()=>setFull(true)}>Full details <ArrowUpRight/></button>}
 </aside>;
 return <div className={compact?"app compact":"app"}>
   <nav><div className="logo"><img src="/mark.svg" alt="ModVI"/><strong>Mod<span>VI</span></strong></div>
   <button title="Toggle sidebar" aria-label="Toggle sidebar" onClick={()=>{save("compact",String(!compact));setCompact(!compact)}}><PanelLeft/><span>Collapse</span></button>
   {nav("Library",<Library/>)}{nav("Updates",<Download/>)}{nav("Changes",<History/>)}{nav("Profiles",<Layers/>)}{nav("Frameworks",<Puzzle/>)}<div className="push"/>{nav("Inventory",<Box/>)}
   {nav("Help",<BookOpen/>)}{nav("Settings",<Settings/>)}<button className="appVersion" title="ModVI updates" aria-label="ModVI updates" onClick={()=>openUpdater(true)}><Download/><span>v{metadata.version.replace("+",".")}</span>{appUpdates.pending&&<i className="updateDot"/>}</button></nav>
   {showUpdater&&<dialog className="appUpdateDialog" aria-label="ModVI updates" role="dialog" ref={el=>{if(el&&!el.open)el.showModal()}} onClose={()=>openUpdater(false)}>
    <div className="line"><h2>Application updates</h2><button aria-label="Close updates" onClick={()=>openUpdater(false)}><X/></button></div>{appUpdates.panel}
   </dialog>}
   {runners.dialog}<main><header>{runners.button}{runner&&<span className="runnerMode">{runners.active?.offline?"Unavailable":locked?tequila?"Direct imports":"Inventory only":runners.active?.mode==="Experimental"?"Experimental":""}</span>} <ChevronRight/> {page}<div className="push"/><small>{busy?"Working…":demo?(isTauri()?"No runner":"Sample library"):page==="Inventory"?"Local inventory":""}</small>

   {inbox.button}<button className="primary" disabled={busy||blockImport} title={"Add to "+runnerLabel} onClick={()=>{if(!runner||!library){navigate("Setup");setError("Choose both a library and runner folder to add mods.");return}setAdding(true)}}>+ Add mod</button></header>
   {!blockImport&&adding&&<AddMod tequila={tequila} repo={setupRepo} runner={runner} library={library} drop={drop} close={()=>{setRepo("");setDrop(undefined);setAdding(false)}} refresh={async()=>{navigate("Library");chooseScope(runner);await refresh()}}/>}
   {error&&<p role="alert">{error}</p>}
   {page==="Library"&&hasShared&&<div className="libraryScope"><button aria-pressed={!filter} onClick={()=>chooseScope("all")}>All runners</button>{runners.saved.map(r=><button key={r.path} title={r.path} disabled={r.offline||r.review} aria-pressed={filter===r.path} onClick={()=>chooseScope(r.path)}>{filterName(r.path)} only</button>)}{filter&&filter!==runner&&<small>Viewing {filterName(filter)} · Add mod targets {runnerLabel}</small>}</div>}
   {page==="Updates"&&appUpdates.available&&!showUpdater&&appUpdates.panel} {tequila&&page==="Frameworks"?<section className="packages frameworksPage"><h1>Frameworks</h1><TequilaFrameworks key={runner} runner={runner}/></section>:shared?<SharedLibrary filter={filter} key={JSON.stringify([library,runner,filter])} revision={revision} library={library} runners={runners.saved} current={runner} manage={()=>runners.show(true)} entries={entries} refresh={refresh}/>:locked&&["Library","Updates","Changes","Profiles","Frameworks"].includes(page)?<section className="setup"><h1>{runnerLabel}</h1><p>{!runners.ready?"Checking installation…":runners.active?.offline?"Reconnect this installation or choose another runner.":runners.active?.name==="Tequila"?"Use Library for saved mods and Frameworks to check VISE. Manage updates and profiles in Tequila.":"Inventory only. Manage mods and frameworks in the launcher until deployment support is verified."}</p><button onClick={()=>navigate("Inventory")}>View inventory</button> <button onClick={()=>runners.show(true)}>Switch runner</button></section>:page==="Notifications"?inbox.panel:page==="Help"?<Guide/>:page==="Frameworks"?<section className="packages frameworksPage">
   <h1>Frameworks</h1>
   {runner?<Frameworks runner={runner} refreshInventory={refresh}/>:<aside className="frameworkCard"><div className="frameworkHead">
    <span className="workIcon"><Puzzle/></span><div><h2>VISE</h2><p>Select a runner to check your installation.</p></div>
    <button onClick={()=>navigate("Settings")}>Choose runner</button>
   </div></aside>}
   <aside className="frameworkCard">
    <div className="frameworkHead">
     <span className="workIcon keystoneIcon"><Boxes/></span>
     <div><div className="cardTitle"><h2>Keystone</h2><small className="pill">Experimental</small></div>
      <p>Inspect mod manifests and diagnose setup issues without changing native launch.</p></div>
    </div>
    <div className="frameworkActions">
     <button disabled={busy} onClick={()=>inspect(false)}><FileSearch/>Read manifests</button>
     <button disabled={busy} onClick={()=>inspect(true)}><Stethoscope/>Run doctor…</button>
     <small>Doctor uses Keystone’s configured game and port.</small>
    </div>
    {report&&<pre className="frameworkReport">{report}</pre>}
   </aside>
   </section>:(["Updates","Changes","Profiles"].includes(page)||(page==="Library"&&(isTauri()||runner&&library)))? (runner&&library?<Packages initialMod={initialMod} page={page} key={runner+library} revision={revision} runner={runner} library={library} entries={entries} refresh={refresh}/>:<section className="setup"><h1>Connect your setup</h1><p>Choose a runner and library to manage mods. You can review existing files in Inventory with only a runner selected.</p><button onClick={()=>navigate("Setup")}>Choose folders</button></section>):(page==="Settings"||page==="Setup")?<SettingsPage tequila={tequila} locked={locked} discovered={runners.count} key={page} guide={page==="Setup"} go={navigate} runner={runner} library={library} runnerLabel={runnerLabel} count={entries.length} busy={busy} choose={choose} connect={(lib,p)=>{if(!lib&&p)void runners.detected(p);else connect(lib,p)}} auto={appUpdates.auto} schedule={appUpdates.schedule}/>:full&&item? <section className="detail">{panel}</section>:<>
   <div className="banner"><div className="eyebrow">{demo?(isTauri()?"INVENTORY":"DESIGN PREVIEW"):runnerLabel.toUpperCase()}</div><h1>{demo?(isTauri()?"Choose a runner":"Sample library"):"Local inventory"}</h1>
   <div>{all.length} {demo&&!isTauri()?"examples":all.length===1?"file":"files"}　 ·　 {all.filter(marked).length} favorites</div></div>
   <div className="tools">{!locked&&page==="Inventory"&&runner&&library&&<div className="switch">{["Physical","By mod"].map((v,j)=><button key={v} aria-pressed={logical===!!j} onClick={()=>{group(!!j);save("inventoryMode",j?"logical":"physical")}}>{v}</button>)}</div>}{page==="Inventory"&&!grouped&&<button aria-pressed={false} onClick={()=>navigate("Favorites")}><Star/> Starred files</button>}{page==="Favorites"&&<button onClick={()=>navigate("Inventory")}>All files</button>}
   <div className="push"/>
   <label><Search/><input type="search" aria-label="Search" placeholder={demo?"Search library":"Find file or mod"} value={query} onChange={e=>{setQuery(e.target.value);select("")}}/>{query&&<button aria-label="Clear" onClick={()=>setQuery("")}><X/></button>}</label>
   {!grouped&&<div className="switch">{[["List",List],["Grid",LayoutGrid],["Table",Table2]].map(([v,Icon])=><button key={String(v)} aria-label={String(v)} title={String(v)} aria-pressed={view===v} onClick={()=>{setView(String(v));save("view",String(v))}}><Icon/></button>)}</div>}
   {!demo&&<button disabled={busy} aria-label="Rescan" title="Rescan" onClick={refresh}><RefreshCw/></button>}</div>
   {grouped?<LogicalInventory runner={runner} library={library} query={query} revision={revision} entries={entries} reveal={path=>reveal({path,kind:"",size:0})}/>:<div className="body"><section className={view}>{rows.map(e=><div className="inventoryRow" key={e.path}><button className="row" aria-pressed={item===e} onClick={()=>select(e.path)}><Art item={e}/><div className="name"><b>{label(e)}</b><small>{e.kind}</small>{!demo&&<span className={e.owner?"byMod":"byMod untracked"}>{owner(e)}</span>}</div>{marked(e)&&<Star/>}<small>{e.version??bytes(e.size)}</small></button>{!demo&&reveal(e)}</div>)}
   {!rows.length&&<p>{busy?"Reading folders…":error?"Check the folder settings.":query?"No matches.":page==="Favorites"?"Star an item in Inventory to keep it here.":"No supported plugin files found."}</p>}</section>{panel}</div>}</>}
   </main></div>
}
