import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Archive, FolderOpen, History, X, ShieldAlert, CheckCircle2 } from "lucide-react";
import "./AddMod.css";
import {destination,Deployment,type Manifest,type Plan} from "./Manifest";
import Dependencies from "./Dependencies";
import Collection,{type Catalog} from "./Collection";
import Frameworks from "./Frameworks";

type Receipt = {source:string; files:string[]; bytes:number};
type Preview = {update?:{source:string;previous:Record<string,string>};conflict?:string;manifest:Manifest;shared:string[];kept:{path:string;current:string;defaults:string}[];token:number; receipt:Receipt; runner:string};
type RecordRow = {id:number; receipt:Receipt; complete:boolean};
type Props = {repo:string;frameworks:()=>void;drop:string;runner:string; library:string; close:()=>void; refresh:()=>Promise<void>};
type Asset={id:number;name:string;size:number;digest:string|null};
type Release={tag_name:string;prerelease:boolean;assets:Asset[]};

function Files({receipt}:{receipt:Receipt}) {
 return <><p>{receipt.files.length} files · {receipt.bytes.toLocaleString()} bytes</p>
 <div className="destinations">{receipt.files.map(path=><code key={path}>{destination(path)}</code>)}</div></>;
}

export default function AddMod({repo,frameworks,drop,runner,library,close,refresh}:Props){
 const dialog=useRef<HTMLDialogElement>(null);
 const [preview,setPreview]=useState<Preview>();
 const [records,setRecords]=useState<RecordRow[]>();
 const [busy,setBusy]=useState("");
 const [error,setError]=useState("");
 const [dirty,setDirty]=useState(false);
 useEffect(()=>{setDirty(false);approve(false)},[preview]);
 function remap(plan:Plan){void run("Rechecking destinations…",async()=>setPreview(await invoke<Preview>("remap",{token:preview?.token,...plan})))}
 const [approved,approve]=useState(false);
 const [done,setDone]=useState<Receipt>();
 const [link,setLink]=useState(repo);
 const [catalog,setCatalog]=useState<Catalog>();
 const [release,setRelease]=useState<Release>();
 const [guided,guideFor]=useState(""),[direct,urlMode]=useState(false);
 const [github,showGithub]=useState(!!repo);
 useEffect(()=>{const el=dialog.current!;el.showModal();return ()=>el.close()},[]);
 useEffect(()=>{if(drop&&!busy&&!preview&&!done){setRecords(undefined);showGithub(false);guideFor("");setError("")}},[drop])
 const [prefix,setPrefix]=useState("");
 const [rules,setRules]=useState<string[]>(()=>JSON.parse(localStorage.getItem("modvi.rules")||"[]"));
 const [setupPath,setSetupPath]=useState("");
 const [selected,select]=useState("");
 const analysis=preview?.manifest.analysis;
 const matched=preview?.kept.filter(k=>/^:scripts\/.*\.luau?$/i.test(k.path)&&!preview.shared.includes(k.path))||[];
 const trackingOnly=matched.length>0&&preview?.receipt.files.length===preview?.kept.length;
 const preference="modvi.method."+preview?.receipt.source.split(" · ")[0];
 useEffect(()=>{
   const saved=localStorage.getItem(preference);
   select(analysis?.external_only||saved!=="managed"?analysis?.installers[0]||"":"");
 },[preview]);
 const [result,report]=useState("");
 function stage(launch:boolean){
   if(!preview||!approved||!selected)return;
   void run(launch?"Waiting for publisher setup…":"Extracting to a new folder…",async()=>{
     const response=await invoke<{path:string;message:string}|null>("stage_setup",{token:preview.token,installer:selected,launch});
     if(!response)return;
     setSetupPath(response.path);report(response.message);localStorage.setItem(preference,"installer");
     await refresh();
   });
 }
 function dismiss(){if(!busy){void invoke("discard");close()}}
 async function run(label:string,task:()=>Promise<void>){
   setError("");setBusy(label);
   try{await task()}catch(e){dialog.current?.scrollTo(0,0);const message=String(e);if(message==="guided:vise"){guideFor("vise")}else setError(message)}finally{setBusy("")}
 }
 function inspect(folder:boolean){
   void run("Inspecting package…",async()=>{
    const result=await invoke<Preview|null>("inspect_local",{runner,library,folder,prefix});
    if(result)setPreview(result);
   });
 }
 function install(){
   if(!preview||!approved||dirty||preview.conflict)return;
   void run("Installing and verifying…",async()=>{
    try{await invoke("install_native",{token:preview.token});localStorage.setItem(preference,"managed");setDone(preview.receipt);await refresh()}
    finally{setPreview(undefined);approve(false)}
   })
 }
 function back(){setCatalog(undefined);guideFor("");urlMode(false);if(!preview)showGithub(false);setRelease(undefined);setPreview(undefined);setRecords(undefined);approve(false);setError("");void invoke("discard")}
 useEffect(()=>{if(repo&&!repo.includes("/releases/"))lookup()},[repo]);
 function lookup(){
   void run("Looking up public releases…",async()=>{
     if(direct){setPreview(await invoke<Preview>("zip_link",{runner,library,link:link.trim()}));return}
     setRelease(undefined);
     if(!link.includes("/releases/")){
       const found=await invoke<Catalog|null>("collection_catalog",{link:link.trim(),runner}).catch(async e=>{
         const fallback=await invoke<Release>("github_release",{link:link.trim()}).catch(()=>null);
         if(!fallback)throw e;
         setRelease(fallback);return undefined
       });
       if(found===undefined)return;
       if(found){setCatalog(found);return}
     }
     setRelease(await invoke<Release>("github_release",{link:link.trim()}));
   });
 }
 function download(asset:Asset){
   void run("Downloading and inspecting ZIP…",async()=>{
     setPreview(await invoke<Preview>("github_preview",{link:link.trim(),tag:release?.tag_name,assetId:asset.id,runner,library}));
   });
 }
 return <dialog ref={dialog} className="addmod" aria-labelledby="mod-title" onCancel={e=>{e.preventDefault();dismiss()}}>
 <div className="line"><h2 id="mod-title">{done?"Files verified":records?"Install history":preview?"Review installation":"Add mod"}</h2>
 <button aria-label="Close" disabled={!!busy} onClick={dismiss}><X/></button></div>
 {busy&&<p role="status">{busy}<progress/></p>}{error&&<p role="alert">{error}</p>}
 <fieldset disabled={!!busy}>
 {catalog?<Collection runner={runner} library={library} install={(ids,expected)=>void run("Verifying selected files and installing…",async()=>{
   await invoke("install_collection",{runner,library,link:"https://github.com/"+catalog.repo,revision:catalog.commit,ids,expected});
   await refresh();close()
 })} catalog={catalog} back={()=>setCatalog(undefined)}/>:setupPath?<><h3>Publisher setup</h3><p>{result}</p><p>Keep this folder for the publisher’s undo tool. Verify again in Library after setup exits. ModVI does not control external changes.</p><code>{setupPath}</code><button onClick={dismiss}>Close</button></>:done?<><h3><CheckCircle2/> {done.source}</h3><Files receipt={done}/>
 <p>{done.files.some(f=>f.startsWith(":scripts/"))?"Check VISE, vise-luau.asi and the script in your active profile.":done.files.some(f=>f.startsWith(":plugins/"))?"Check your plugin loader.":"Check the native mod switches in the launcher."} In-game loading is still unverified.</p>
 <button className="primary wide" onClick={dismiss}>Back to library</button></>:
 records?<>{!records.length&&<p>No recorded installs for this runner folder.</p>}
 {records.map(r=><details key={r.id}><summary>{r.receipt.source} · {r.complete?"Files verified at install":"Interrupted — check files"}</summary><Files receipt={r.receipt}/></details>)}
 <button className="wide" onClick={back}>Back</button></>:
 preview?<><h3>{preview.receipt.source}</h3><code>{runner}</code>
 <Dependencies source={preview.receipt.source} manifest={preview.manifest} runner={runner}/>
 {analysis&&<aside><div className="eyebrow">INSTALLATION METHOD</div><p>{analysis.reason}</p>
 {!analysis.external_only&&<button aria-pressed={!selected} className={!selected?"primary":""} onClick={()=>{select("");approve(false)}}>Managed · {analysis.directories?.length?analysis.directories.join(" + "):analysis.script?"scripts":analysis.plugin?"plugins":"mods"} {!analysis.installers.length?"· Recommended":""}</button>}
 {analysis.installers.map(path=><button key={path} aria-pressed={selected===path} className={selected===path?"primary":""} onClick={()=>{select(path);approve(false)}}>Publisher setup · {path}{analysis.installers.length===1?" · Recommended":""}</button>)}
 {analysis.installers.length>0&&<p>Prefer publisher setup when special migration steps are required. Choose managed copying only if the author supports it. Your last choice is remembered.</p>}
 {analysis.plugin&&<p>Check release notes for obsolete files from earlier versions. Untracked files are never deleted automatically.</p>}
 {analysis.requires_vise&&<><p>Check VISE before continuing.</p><Frameworks compact runner={runner} manage={frameworks}/></>}</aside>}
 {selected?<><p>ModVI archives the package and copies any existing mapped files before setup. Check the destination in the installer. Back up saves separately. Publisher setup can change other files outside this plan.</p>
 <label><input type="checkbox" checked={approved} onChange={e=>approve(e.target.checked)}/>I trust this package and closed the runner and game.</label>
 <div className="line"><button onClick={back}>Cancel</button><button disabled={!approved} onClick={()=>stage(false)}>Open extracted folder</button>
 <button className="primary" disabled={!approved} onClick={()=>stage(true)}>Run setup…</button></div></>:<>{preview.conflict&&<p role="alert">{preview.conflict} Review the layout below or cancel. Files will not be overwritten.</p>}<Deployment key={preview.token} manifest={preview.manifest} onReview={remap} dirty={setDirty}/>{dirty&&<p role="alert">Rebuild your preview before installing.</p>}
 {preview.shared.map(f=><code key={f}>Share identical asset · {f}</code>)}{preview.update&&<aside><h3>Update local package</h3><p>Replaces managed files from {preview.update.source}. Confirm this is the same mod. Settings and the previous version are retained for rollback.</p>{Object.keys(preview.update.previous).map(f=><code key={f}>{destination(f)}</code>)}</aside>}{!preview.update&&matched.length>0&&!preview.conflict&&<aside><h3>Matching scripts already installed</h3>{matched.map(k=><code key={k.path}>{destination(k.path)}</code>)}<p>These files match the package exactly. Tracking leaves them in place and lets ModVI disable or uninstall them later.</p></aside>}
 {preview.kept.filter(k=>!preview.shared.includes(k.path)&&!matched.includes(k)).map(k=><details key={k.path} open><summary>Keep existing · {k.path}</summary><small>Current and bundled text · first 16 KiB each. Cancel to edit before installing.</small><div className="compare">{[k.current,k.defaults].map((t,i)=><div key={i}><b>{i?"New defaults":"Your settings"}</b><pre>{t.split("\n").map((line,j)=><span key={j} style={{display:"block",background:line!==[k.defaults,k.current][i].split("\n")[j]?"#514426":""}}>{line||" "}</span>)}</pre></div>)}</div></details>)}
 <p><ShieldAlert/> Mods and bundled helpers can run code when loaded. Compatibility and dependencies are unverified. {preview.update?"Only the listed managed package will be updated.":"No existing files will be replaced."}</p>
 <label><input type="checkbox" checked={approved} onChange={e=>approve(e.target.checked)}/>I trust this package, backed up my saves and closed the runner and the game.</label>
 <div className="line"><button onClick={back}>Cancel</button><button className="primary" disabled={!approved||dirty||!!preview.conflict} onClick={install}>{preview.update?"Update local package":trackingOnly?matched.length===1?"Track existing script":"Track existing scripts":matched.length?"Install and track":"Install files"}</button></div></>}</>:
 guided?<><h3>VISE</h3><Frameworks runner={runner} manage={frameworks}/><button onClick={back}>Back</button></>:
 github?<><h3>{direct?"Import from URL":"Import from GitHub"}</h3>
 <p>{direct?"Paste a public GitHub release asset URL ending in .zip.":"Paste a public repository URL or a release tag page."}</p>
 <input type="url" aria-label="GitHub repository or release URL" placeholder="https://github.com/owner/repository" value={link} onChange={e=>{setLink(e.target.value);setRelease(undefined);setError("")}} onKeyDown={e=>{if(e.key==="Enter"&&link.trim())lookup()}}/>
 <button className="primary" disabled={!link.trim()} onClick={lookup}>{direct?"Inspect ZIP":"Find collection or release"}</button>
 {release&&<><h3>{release.tag_name}{release.prerelease?" · Prerelease":""}</h3>
 <small>Choose a mod ZIP to inspect its installation method.</small>
 {release.assets.map(a=><button key={a.id} disabled={a.size>256*1024*1024} className="asset" onClick={()=>download(a)}>
 {a.name}<small>{(a.size/1048576).toFixed(1)} MiB · {a.size>256*1024*1024?"Over 256 MiB limit":a.digest?"SHA-256 will be checked":"No published checksum"}</small></button>)}</>}
 <button onClick={back}>Back</button></>:
 <><p>Drop an archive or folder here, or choose a source.</p>
 <div className="sourcePair">{[false,true].map(url=><button key={String(url)} onClick={()=>{showGithub(true);setLink("");setRelease(undefined);urlMode(url);setError("")}}>{url?"Import from URL":"Import from GitHub"}</button>)}</div>
 {drop&&<button onClick={()=>void run("Inspecting…",async()=>setPreview(await invoke<Preview>("drop_package",{runner,library,path:drop,prefix})))}>Inspect dropped package · {drop.split(/[\\/]/).pop()}</button>}
 {(error||prefix)&&<> <details><summary>Personal layout recipes</summary><p>Use only this folder inside the package. Leave blank for automatic detection.</p>
 <input type="url" list="recipes" placeholder="Example: release/bin" value={prefix} onChange={e=>setPrefix(e.target.value)}/>
 <datalist id="recipes">{rules.map(r=><option key={r}>{r}</option>)}</datalist>
 <button disabled={!prefix} onClick={()=>{const next=[...new Set([...rules,prefix])];setRules(next);localStorage.setItem("modvi.rules",JSON.stringify(next))}}>Save folder rule</button></details></>}
 <button onClick={()=>inspect(false)}><Archive/>Choose ZIP, 7Z or RAR</button>
 <button onClick={()=>inspect(true)}><FolderOpen/>Choose extracted folder</button>
 <small>7Z and RAR require 7-Zip. Maximum package size is 256 MiB.</small>
 <div className="eyebrow">FRAMEWORKS</div><Frameworks runner={runner} compact manage={frameworks}/>

 <button onClick={()=>void run("Reading history…",async()=>setRecords(await invoke<RecordRow[]>("history",{library,runner})))}><History/>Install history</button></>}
 </fieldset></dialog>
}
