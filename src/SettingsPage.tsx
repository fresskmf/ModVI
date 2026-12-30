import {useEffect,useState} from "react";
import {invoke,isTauri} from "@tauri-apps/api/core";
import {ArrowRight,CheckCircle2,FolderOpen,Gamepad2,HardDrive} from "lucide-react";
import Backups from "./Backups";
import metadata from "../package.json";

type Props={
 tequila?:boolean;locked:boolean;discovered:number;guide:boolean; runner:string; library:string; busy:boolean; count:number; runnerLabel:string;
 go:(page:string)=>void; choose:(library:boolean)=>void; connect:(library:boolean,path:string)=>void;
 auto:boolean; schedule:(value:boolean)=>void;
};
const groups=["General","Appearance","Runners","Storage","Updates","Backup and recovery","About"];
function Preference({id,label}: {id:string;label:string}){
 const key="modvi."+id;
 const [on,set]=useState(()=>(localStorage.getItem(key)??localStorage.getItem("sidelane."+id))!=="off");
 return <label className="settingToggle"><input type="checkbox" checked={on} onChange={e=>{
   const value=e.target.checked;
   localStorage.setItem(key,value?"on":"off");set(value);
   if(id==="motion")document.body.classList.toggle("still",!value);
 }}/>{label}</label>
}

export default function SettingsPage({tequila,locked,discovered,guide,runner,library,busy,count,runnerLabel,go,choose,connect,auto,schedule}:Props){
 const fileCount=count+" inventory "+(count===1?"file":"files");
 const [suggestion,suggest]=useState("");
 const [status,report]=useState("");
 const [section,select]=useState(groups[0]);
 useEffect(()=>{
   if(isTauri()&&!runner)invoke<string|null>("discover_vodka").then(v=>suggest(v||"")).catch(()=>suggest(""));
 },[runner]);
 useEffect(()=>{
   if((locked&&!tequila)||!runner||!guide||!isTauri())return;
   let alive=true;
   report("Checking local VISE files…");
   invoke<{verified:boolean;missing:string[];total:number;off:boolean}>("framework_status",{runner})
     .then(s=>{if(alive)report(s.off?"VISE proxy disabled":s.verified?"VISE verified":s.missing.length===s.total?"VISE not detected":tequila?"VISE core detected":"Review VISE files")})
     .catch(()=>{if(alive)report("Framework check unavailable")});
   return()=>{alive=false};
 },[runner,guide,locked,tequila]);
 function folder(lib:boolean){
   const path=lib?library:runner;
   return <aside className="workCard" key={String(lib)}>
     <div className="cardTop"><span className="workIcon">{lib?<HardDrive/>:<Gamepad2/>}</span><div>
     <h2>{lib?"Library folder":"Runner installation"}</h2>
     <p>{lib?"Reopen your ModVI library or choose an empty folder outside the game and runner. Switching leaves deployed files in place.":"Automatic configuration · "+discovered+" new installations. Register a runner or switch without copying files."}</p></div></div>
     <code>{path||(!lib&&suggestion?"Detected · "+suggestion:"No folder selected")}</code>
     <div className="actions">
     {!lib&&!path&&suggestion&&<button className="primary" disabled={busy} onClick={()=>connect(false,suggestion)}>Use detected VODKA</button>}
     <button disabled={busy} onClick={()=>choose(lib)}><FolderOpen/>{!lib?"Manage runners":path?"Change folder":"Choose folder"}</button>
     {path&&<button disabled={busy} onClick={()=>connect(lib,"")}>Disconnect</button>}</div>
   </aside>
 }
 const policy=<aside className="workCard"><h2>Update checks</h2>
   <label className="settingToggle"><input type="checkbox" checked={auto} onChange={e=>schedule(e.target.checked)}/>Check ModVI on startup and daily</label>
   <Preference id="modChecks" label="Check mods, publisher releases and VISE automatically"/>
   <p>Checks only fetch release information. You approve downloads and installation separately. Change pins and release channels on each mod’s Versions tab.</p>
   {!guide&&<button onClick={()=>go("Updates")}>Review updates <ArrowRight/></button>}
 </aside>;
 const review=<aside className="workCard"><h2>Review your setup</h2>
   <p role="status">{runner?(busy?"Scanning…":runnerLabel+" · "+fileCount+" · "+(locked&&!tequila?"Inventory only":status)):"Choose a runner to scan existing files."}</p>
   <p>Only install VISE if your mods require it. Review existing files before tracking them in Changes. Keep launching through your runner.</p>
   <div className="actions">{["Inventory","Frameworks","Changes"].map(p=><button key={p} disabled={!runner||busy||locked&&p!=="Inventory"&&!(tequila&&p==="Frameworks")||(p==="Changes"&&!library)} onClick={()=>go(p)}>{p}</button>)}</div>
 </aside>;
 if(guide)return <section className="packages preferences"><div className="line"><h1>Set up ModVI</h1><div className="push"/><button onClick={()=>go("Library")}>Skip for now</button></div>
   <p>Connect your installation and pick a home for your packages. No mods will be installed during setup.</p>
   <div className="prefGrid">{folder(false)}{folder(true)}{review}{policy}</div>
   <button className="primary" disabled={busy||!runner||((!locked||tequila)&&!library)} onClick={()=>go(locked&&!tequila?"Inventory":"Library")}><CheckCircle2/>{locked&&!tequila?"Open inventory":"Open library"}</button></section>;
 const panels=[
   <aside className="workCard"><h2>General</h2><p>{runner?runnerLabel+" · "+fileCount:"No runner connected"} · {library?"Library connected":"No library selected"}</p><div className="actions"><button onClick={()=>go("Setup")}>Open setup guide</button><button onClick={()=>go("Inventory")}>Review inventory</button></div></aside>,
   <aside className="workCard"><h2>Appearance</h2><Preference id="art" label="Load public GitHub artwork"/><Preference id="motion" label="Interface motion"/><p>Accent colors follow your selected runner. Library and Inventory remember their own layouts.</p></aside>,
   folder(false),
   <>{folder(true)}<aside className="workCard"><h2>Version storage</h2><p>Choose retention on each mod’s Versions tab. Review unused data in Changes before approving removal.</p><button disabled={!runner||!library} onClick={()=>go("Changes")}>Review storage</button></aside></>,
   policy,
   <Backups library={library} activate={path=>{connect(true,path);go("Changes")}}/>,
   <aside className="workCard"><h2>ModVI {metadata.version}</h2><p>Windows mod manager for native VODKA setups. The game still starts in your launcher.</p><button onClick={()=>go("Updates")}>Check for updates</button></aside>
 ];
 return <section className="packages preferences"><h1>Settings</h1><div className="settingsLayout">
   <div className="settingLinks">{groups.map(name=><button key={name} aria-pressed={section===name} onClick={()=>select(name)}>{name}</button>)}</div>
   <div key={section}>{panels[groups.indexOf(section)]}</div></div></section>
}
