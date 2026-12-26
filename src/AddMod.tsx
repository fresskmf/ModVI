import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Archive, FolderOpen, History, X, ShieldAlert, CheckCircle2 } from "lucide-react";
import "./AddMod.css";

type Receipt = {source:string; files:string[]; bytes:number};
type Preview = {token:number; receipt:Receipt; runner:string};
type RecordRow = {id:number; receipt:Receipt; complete:boolean};
type Props = {runner:string; library:string; close:()=>void; refresh:()=>Promise<void>};
type Asset={id:number;name:string;size:number;digest:string|null};
type Release={tag_name:string;prerelease:boolean;assets:Asset[]};

function Files({receipt}:{receipt:Receipt}) {
 return <><p>{receipt.files.length} files · {receipt.bytes.toLocaleString()} bytes</p>
 <div className="destinations">{receipt.files.map(path=><code key={path}>mods/{path}</code>)}</div></>;
}

export default function AddMod({runner,library,close,refresh}:Props){
 const dialog=useRef<HTMLDialogElement>(null);
 const [preview,setPreview]=useState<Preview>();
 const [records,setRecords]=useState<RecordRow[]>();
 const [busy,setBusy]=useState("");
 const [error,setError]=useState("");
 const [approved,approve]=useState(false);
 const [done,setDone]=useState<Receipt>();
 const [link,setLink]=useState("");
 const [release,setRelease]=useState<Release>();
 const [github,showGithub]=useState(false);
 useEffect(()=>{const el=dialog.current!;el.showModal();return ()=>el.close()},[]);
 function dismiss(){if(!busy){void invoke("discard");close()}}
 async function run(label:string,task:()=>Promise<void>){
   setError("");setBusy(label);
   try{await task()}catch(e){setError(String(e))}finally{setBusy("")}
 }
 function inspect(folder:boolean){
   void run("Inspecting package…",async()=>{
    const result=await invoke<Preview|null>("inspect_local",{runner,library,folder});
    if(result)setPreview(result);
   });
 }
 function install(){
   if(!preview||!approved)return;
   void run("Installing and verifying…",async()=>{
    try{await invoke("install_native",{token:preview.token});setDone(preview.receipt);await refresh()}
    finally{setPreview(undefined);approve(false)}
   })
 }
 function back(){if(!preview)showGithub(false);setPreview(undefined);setRecords(undefined);approve(false);setError("");void invoke("discard")}
 function lookup(){
   void run("Looking up public releases…",async()=>{
     setRelease(undefined);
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
 {busy&&<p role="status">{busy}</p>}{error&&<p role="alert">{error}</p>}
 <fieldset disabled={!!busy}>
 {done?<><h3><CheckCircle2/> {done.source}</h3><Files receipt={done}/>
 <p>Open VODKA and check the native mods switches. In-game loading is still unverified.</p>
 <button className="primary wide" onClick={dismiss}>Back to library</button></>:
 records?<>{!records.length&&<p>No recorded installs for this VODKA folder.</p>}
 {records.map(r=><details key={r.id}><summary>{r.receipt.source} · {r.complete?"Files verified at install":"Interrupted — check files"}</summary><Files receipt={r.receipt}/></details>)}
 <button className="wide" onClick={back}>Back</button></>:
 preview?<><h3>{preview.receipt.source}</h3><code>{runner}</code><Files receipt={preview.receipt}/>
 <p><ShieldAlert/> Native mods run code when loaded. Compatibility and dependencies are unverified. No existing files will be replaced.</p>
 <label><input type="checkbox" checked={approved} onChange={e=>approve(e.target.checked)}/>I trust this package, backed up my saves and closed VODKA and the game.</label>
 <div className="line"><button onClick={back}>Cancel</button><button className="primary" disabled={!approved} onClick={install}>Install files</button></div></>:
 github?<><h3>Import from GitHub</h3>
 <p>Paste a public repository URL for its latest stable release or select a release by pasting its tag page.</p>
 <input type="url" aria-label="GitHub repository or release URL" placeholder="https://github.com/owner/repository" value={link} onChange={e=>{setLink(e.target.value);setRelease(undefined);setError("")}} onKeyDown={e=>{if(e.key==="Enter"&&link.trim())lookup()}}/>
 <button className="primary" disabled={!link.trim()} onClick={lookup}>Find release</button>
 {release&&<><h3>{release.tag_name}{release.prerelease?" · Prerelease":""}</h3>
 <small>Choose the native mod ZIP. Downloading only prepares a preview.</small>
 {release.assets.map(a=><button key={a.id} disabled={a.size>256*1024*1024} className="asset" onClick={()=>download(a)}>
 {a.name}<small>{(a.size/1048576).toFixed(1)} MiB · {a.size>256*1024*1024?"Over 256 MiB limit":a.digest?"SHA-256 will be checked":"No published checksum"}</small></button>)}</>}
 <button onClick={back}>Back</button></>:
 <><p>Import a native VODKA mod. Review all destinations before anything is copied.</p>
 <button onClick={()=>{showGithub(true);setError("")}}>Import from GitHub</button>
 <button onClick={()=>inspect(false)}><Archive/>Choose ZIP archive</button>
 <button onClick={()=>inspect(true)}><FolderOpen/>Choose extracted folder</button>
 <small>Choose a package with a mods folder or loose DLL or ASI files. Up to 256 MiB. Official installers require separate setup.</small>
 <button onClick={()=>void run("Reading history…",async()=>setRecords(await invoke<RecordRow[]>("history",{library,runner})))}><History/>Install history</button></>}
 </fieldset></dialog>
}
