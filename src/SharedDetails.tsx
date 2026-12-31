import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {ArrowLeft,FileText} from "lucide-react";
import {Documents,Deployment,type Manifest} from "./Manifest";
import Dependencies from "./Dependencies";
import {Artwork,modSections} from "./Packages";
import type {SharedMod} from "./SharedLibrary";

type Details={manifest?:Manifest;profile:string;compatibility:string;history:string[];builds:string[];personal:boolean;fork?:string;pin:boolean;beta:boolean;next?:string};
type Props={initialSection:string;m:SharedMod;library:string;runnerName:string;panel:React.ReactNode;back:()=>void};
export default function SharedDetails({initialSection,m,library,runnerName,panel,back}:Props){
 const [tab,select]=useState(initialSection),[info,set]=useState<Details>(),[error,fail]=useState("");
 const runner=m.path,id=m.id;
 useEffect(()=>{
  let live=true;
  invoke<Details>("shared_library",{library,paths:[runner],action:"details",arg:{target:runner,id}})
   .then(d=>{if(live)set(d)}).catch(e=>{if(live)fail(String(e))});
  return()=>{live=false}
 },[library,runner,id]);
 const manifest=info?.manifest,origin=manifest?.collection;
 const doc={library,runner,id,manifest,readDocument:(file:string)=>invoke<string>("shared_library",{library,paths:[runner],action:"document",arg:{target:runner,id,file}})};
 const settings=m.files.filter(f=>/\.(ini|cfg|json|toml|ya?ml|xml)$/i.test(f));
 const rows=(files:string[])=>files.map((f,i)=><div className="fileRow" key={i}><FileText/><code>{f}</code></div>);
 return <div className="modPage">
  <button className="return" onClick={back}><ArrowLeft/> Back to Library</button>
  <div className="modTitle"><Artwork mod={m} id={runner+id}/><div><small>{runnerName} · {m.status}</small><h1>{m.name}</h1><span>{m.version} · {m.files.length} {m.files.length===1?"file":"files"}</span></div></div>
  <div className="modTabs" aria-label="Mod sections">{[...modSections,"Runners"].map(t=><button key={t} aria-pressed={tab===t} onClick={()=>select(t)}>{t}</button>)}</div>
  <aside className="tabBody">
   {tab==="Runners"?panel:error?<p role="alert">{error}</p>:!info?<progress/>:<>
    {tab==="Overview"&&<><h2>Installation</h2>{origin&&<p>{origin.component.summary}</p>}
     <dl><dt>Runner</dt><dd>{runnerName}</dd><dt>Location</dt><dd>{runner}</dd><dt>Source</dt><dd>{m.source}</dd><dt>Profile</dt><dd>{info.profile||"Default"}</dd><dt>Compatibility</dt><dd>{info.compatibility||"Unknown"}</dd></dl>
     <Documents {...doc} kind="readme"/><button onClick={()=>select("Runners")}>Compare installations</button></>}
    {tab==="Dependencies"&&(origin?<><h2>Collection requirements</h2><p>VISE · Check Frameworks for this runner.</p>{origin.component.requires_prompt_hub&&<p>Requires prompt_hub.luau and prompt_helpers.luau.</p>}{!!origin.component.optional_synergies?.length&&<p>Optional companions · {origin.component.optional_synergies.join(", ")}</p>}</>:<Dependencies source={m.source} manifest={manifest} runner={runner}/>)}
    {tab==="Release notes"&&<><h2>{m.version}</h2>{origin?<><p>{origin.component.summary}</p><code>{origin.commit}</code></>:<Release source={m.source}/>}<Documents {...doc} kind="changes"/></>}
    {tab==="Files"&&<>{manifest?.folder&&<Deployment manifest={manifest}/>}<h2>Managed files · {m.files.length}</h2><p>{runner}</p>{rows(m.files)}</>}
    {tab==="Settings"&&<><h2>Configuration</h2>{settings.length?rows(settings):<p>No tracked configuration files.</p>}<p>This installation is read-only here. Use Runners to manage copies.</p></>}
    {tab==="Versions"&&<><h2>Installed · {m.version}</h2><p>{m.source}</p>{info.pin&&<p>Pinned</p>}{info.next&&<p>Staged · {info.next}</p>}<h4>Rollback history</h4>{info.history.length?rows(info.history):<p>No older versions saved for this installation.</p>}</>}
    {tab==="Personal builds"&&<><h2>Personal builds</h2>{info.personal&&<p>Personal build active</p>}{info.fork&&<p>{info.fork}</p>}{info.builds.length?rows(info.builds):!info.fork&&<p>No saved builds for this installation.</p>}</>}
    {tab==="Licenses"&&<Documents {...doc} kind="license"/>}
   </>}
  </aside>
 </div>
}
function Release({source}:{source:string}){
 const [repo,tag]=source.split(" · ");
 const [body,set]=useState("");
 useEffect(()=>{
  if(!tag||!/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+$/.test(repo))return;
  let live=true;
  invoke<{body?:string}>("github_release",{link:repo+"/releases/tag/"+encodeURIComponent(tag)}).then(r=>{if(live)set(r.body||"No release notes provided.")}).catch(()=>{if(live)set("Release notes unavailable.")});
  return()=>{live=false}
 },[repo,tag]);
 return <p className="notes">{body||source}</p>
}
