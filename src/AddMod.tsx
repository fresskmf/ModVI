import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Archive, FolderOpen, History, X, ShieldAlert, CheckCircle2 } from "lucide-react";
import "./AddMod.css";
import {Deployment,type Manifest,type Plan} from "./Manifest";
import Frameworks from "./Frameworks";

type Receipt = {source:string; files:string[]; bytes:number};
type Preview = {conflict?:string;manifest:Manifest;shared:string[];kept:{path:string;current:string;defaults:string}[];token:number; receipt:Receipt; runner:string};
type RecordRow = {id:number; receipt:Receipt; complete:boolean};
type Props = {frameworks:()=>void;drop:string;runner:string; library:string; close:()=>void; refresh:()=>Promise<void>};
type Asset={id:number;name:string;size:number;digest:string|null};
type Release={tag_name:string;prerelease:boolean;assets:Asset[]};

function Files({receipt}:{receipt:Receipt}) {
 return <><p>{receipt.files.length} files · {receipt.bytes.toLocaleString()} bytes</p>
 <div className="destinations">{receipt.files.map(path=><code key={path}>mods/{path}</code>)}</div></>;
}

export default function AddMod({frameworks,drop,runner,library,close,refresh}:Props){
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
 const [link,setLink]=useState("");
 const [release,setRelease]=useState<Release>();
 const [guided,guideFor]=useState(""),[direct,urlMode]=useState(false);
 const [github,showGithub]=useState(false);
 useEffect(()=>{const el=dialog.current!;el.showModal();return ()=>el.close()},[]);
 useEffect(()=>{if(drop&&!busy&&!preview&&!done){setRecords(undefined);showGithub(false);guideFor("");setError("")}},[drop])
 const [prefix,setPrefix]=useState("");
 const [rules,setRules]=useState<string[]>(()=>JSON.parse(localStorage.getItem("modvi.rules")||"[]"));
 const [guide,setGuide]=useState("");

 function dependency(kind:string,compare:boolean){void run("Checking release…",async()=>setGuide(await invoke<string>("dependency",{runner,kind,compare})))}
 function setup(kind:string){void run("Checking setup…",async()=>setGuide(await invoke<string>("guide",{runner,kind})))}
 function dismiss(){if(!busy){void invoke("discard");close()}}
 async function run(label:string,task:()=>Promise<void>){
   setError("");setBusy(label);
   try{await task()}catch(e){const message=String(e);if(message==="guided:modmee"||message==="guided:vise"){guideFor(message.slice(7));setup("check")}else setError(message)}finally{setBusy("")}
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
    try{await invoke("install_native",{token:preview.token});setDone(preview.receipt);await refresh()}
    finally{setPreview(undefined);approve(false)}
   })
 }
 function back(){guideFor("");urlMode(false);if(!preview)showGithub(false);setRelease(undefined);setPreview(undefined);setRecords(undefined);approve(false);setError("");void invoke("discard")}
 function lookup(){
   void run("Looking up public releases…",async()=>{
     if(direct){setPreview(await invoke<Preview>("zip_link",{runner,library,link:link.trim()}));return}
     setRelease(undefined);
     setRelease(await invoke<Release>("github_release",{link:link.trim()}));
   });
 }
 function download(asset:Asset){
   if(/^https:\/\/github\.com\/Modmee\/modmee-character-editor(?:\/|$)/i.test(link.trim())&&asset.name.endsWith("-Universal.zip")){guideFor("modmee");setup("check");return}
   void run("Downloading and inspecting ZIP…",async()=>{
     setPreview(await invoke<Preview>("github_preview",{link:link.trim(),tag:release?.tag_name,assetId:asset.id,runner,library}));
   });
 }
 return <dialog ref={dialog} className="addmod" aria-labelledby="mod-title" onCancel={e=>{e.preventDefault();dismiss()}}>
 <div className="line"><h2 id="mod-title">{done?"Files verified":records?"Install history":preview?"Review installation":"Add mod"}</h2>
 <button aria-label="Close" disabled={!!busy} onClick={dismiss}><X/></button></div>
 {busy&&<p role="status">{busy}<progress/></p>}{error&&<p role="alert">{error}</p>}
 <fieldset disabled={!!busy}>
 {done?<><h3><CheckCircle2/> {done.source}</h3><Files receipt={done}/>
 <p>Open the launcher and check the native mods switches. In-game loading is still unverified.</p>
 <button className="primary wide" onClick={dismiss}>Back to library</button></>:
 records?<>{!records.length&&<p>No recorded installs for this runner folder.</p>}
 {records.map(r=><details key={r.id}><summary>{r.receipt.source} · {r.complete?"Files verified at install":"Interrupted — check files"}</summary><Files receipt={r.receipt}/></details>)}
 <button className="wide" onClick={back}>Back</button></>:
 preview?<><h3>{preview.receipt.source}</h3><code>{runner}</code>{preview.conflict&&<p role="alert">{preview.conflict} Review the layout below or cancel. Files will not be overwritten.</p>}<Deployment key={preview.token} manifest={preview.manifest} onReview={remap} dirty={setDirty}/>{dirty&&<p role="alert">Rebuild your preview before installing.</p>}
 {preview.shared.map(f=><code key={f}>Share identical asset · {f}</code>)}{preview.kept.filter(k=>!preview.shared.includes(k.path)).map(k=><details key={k.path} open><summary>Keep existing · {k.path}</summary><small>Current and bundled text · first 16 KiB each. Cancel to edit before installing.</small><div className="compare">{[k.current,k.defaults].map((t,i)=><div key={i}><b>{i?"New defaults":"Your settings"}</b><pre>{t.split("\n").map((line,j)=><span key={j} style={{display:"block",background:line!==[k.defaults,k.current][i].split("\n")[j]?"#514426":""}}>{line||" "}</span>)}</pre></div>)}</div></details>)}
 <p><ShieldAlert/> Native mods run code when loaded. Compatibility and dependencies are unverified. No existing files will be replaced.</p>
 <label><input type="checkbox" checked={approved} onChange={e=>approve(e.target.checked)}/>I trust this package, backed up my saves and closed the runner and the game.</label>
 <div className="line"><button onClick={back}>Cancel</button><button className="primary" disabled={!approved||dirty||!!preview.conflict} onClick={install}>Install files</button></div></>:
 guided?<><h3>{guided==="modmee"?"Modmee Character Editor":"VISE"}</h3>
 <p>Guided setup · {guided==="modmee"?"Requires VISE. Extract the Universal ZIP to its own folder. Keep the installer for Undo. Back up your saves and only run setup if you trust the publisher.":"Use the official installer for the current Windows release."}</p>
 <Frameworks runner={runner} compact={guided==="modmee"} manage={frameworks}/>
 {guided==="modmee"&&<>
 <p style={{whiteSpace:"pre-wrap"}}>{guide}</p>
 <button onClick={()=>setup("check")}>Recheck requirements</button>
 <button onClick={()=>dependency("modmee",false)}>Download latest Universal ZIP</button>
 <button onClick={()=>setup("install")}>Choose extracted installer…</button>
 <button onClick={()=>dependency("modmee",true)}>Verify latest files</button></>}
 <button onClick={back}>Back</button></>:
 github?<><h3>{direct?"Import from URL":"Import from GitHub"}</h3>
 <p>{direct?"Paste a public GitHub release asset URL ending in .zip.":"Paste a public repository URL or a release tag page."}</p>
 <input type="url" aria-label="GitHub repository or release URL" placeholder="https://github.com/owner/repository" value={link} onChange={e=>{setLink(e.target.value);setRelease(undefined);setError("")}} onKeyDown={e=>{if(e.key==="Enter"&&link.trim())lookup()}}/>
 <button className="primary" disabled={!link.trim()} onClick={lookup}>{direct?"Inspect ZIP":"Find release"}</button>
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
