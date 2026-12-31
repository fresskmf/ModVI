import {useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {FileText,FolderOpen,PackageCheck,ChevronDown} from "lucide-react";

type Item={kind:string;hash:string;bytes:number;destination:string|null;selectable:boolean};
export const destination=(path:string)=>(path.startsWith(":plugins/")||path.startsWith(":scripts/"))?path.slice(1):"mods/"+path;
export type Manifest={collection?:import("./Collection").Origin|null;analysis?:{method:string;loader?:string;loose_asi?:string;version?:string;directories?:string[];documents?:string[];evidence?:{name:string;kind:string;origin:string;line:string}[];reason:string;installers:string[];external_only:boolean;plugin:boolean;script?:boolean;requires_vise:boolean};folder:string;root:string;prefix:string;items:Record<string,Item>;extras:string[];omit:string[]};
export type Plan={root:string;prefix:string;extras:string[];omit:string[]};
type Props={manifest:Manifest;onReview?:(plan:Plan)=>void;dirty?:(changed:boolean)=>void};
export function Deployment({manifest,onReview,dirty}:Props){
 const [root,setRoot]=useState(manifest.root),[prefix,setPrefix]=useState(manifest.prefix);
 const [selected,choose]=useState<string[]>(Object.keys(manifest.items).filter(f=>manifest.items[f].destination));
 const rows=Object.entries(manifest.items);
 const archived=rows.filter(([,f])=>!f.destination).length;
 const [editing,setEdit]=useState(false);
 const unassigned=rows.filter(([,f])=>!f.destination&&!f.selectable&&["Asset","Settings","Script","Plugin"].includes(f.kind));
 function update(){
 const eligible=rows.filter(([,f])=>f.selectable);
 onReview?.({root,prefix,extras:eligible.filter(([f,v])=>selected.includes(f)&&["Documentation","Source","License"].includes(v.kind)).map(([f])=>f),omit:eligible.filter(([f,v])=>!selected.includes(f)&&!["Documentation","Source","License"].includes(v.kind)).map(([f])=>f)})
 }
 return <div className="manifestPanel">
 <div className="groupHead"><b><PackageCheck/>Deployment plan</b><small>{rows.length-archived} to runner · {archived} library only</small></div>
 {unassigned.length>0&&<p className="warn">Review library-only files before installing · {unassigned.map(([f])=>f).join(", ")}</p>}
 <div className="mapping">{rows.map(([f,item])=><div key={f}>
 {onReview&&editing&&item.selectable&&<input type="checkbox" aria-label={"Deploy "+f} checked={selected.includes(f)} onChange={e=>{choose(e.target.checked?[...selected,f]:selected.filter(x=>x!==f));dirty?.(true)}}/>}
 <div><code>{f}</code><small>{item.kind} · {item.destination?destination(item.destination):"Library only"}</small></div>
 </div>)}</div>
 {onReview&&<>
 <p>Keep required assets and license notices with the mod. Review unfamiliar files before approving.</p>
 <button onClick={()=>setEdit(!editing)}>Customize layout <ChevronDown/></button>
 {editing&&<><p>Select files to deploy. Keep the destination blank unless your loader supports a subfolder.</p>
 <input type="text" aria-label="Package source folder" placeholder="Source folder · automatic" value={root} onChange={e=>{setRoot(e.target.value);dirty?.(true)}}/>
 <input type="text" disabled={!!manifest.analysis?.directories?.length&&!manifest.analysis.loose_asi} aria-label="Destination subfolder" placeholder={manifest.analysis?.loose_asi?"Optional subfolder under selected loader":manifest.analysis?.directories?.length?"Package controls each destination":manifest.analysis?.script?"Subfolder under scripts · optional":manifest.analysis?.plugin?"Subfolder under plugins · optional":"Subfolder under mods · optional"} value={prefix} onChange={e=>{setPrefix(e.target.value);dirty?.(true)}}/>
 <button onClick={update}>Rebuild preview</button></>}
 </>}
 </div>
}
type ModProps={runner:string;library:string;id:string;manifest?:Manifest};
export function Archive({runner,library,id,manifest,refresh}:ModProps&{refresh:()=>Promise<void>}){
 const [preview,review]=useState<{token:string;manifest:Manifest}>(),[error,fail]=useState(""),[busy,wait]=useState(false);
 async function act(action:string,keep:string[]=preview?.manifest.extras||[]){
 wait(true);fail("");
 try{
 if(action==="organize"&&!await invoke<boolean>("approve",{question:"Close the runner and game. Archive these managed files and remove only the library-only entries from the runner? The previous layout will be saved in Versions."}))return;
 const result=await invoke<{token:string;manifest:Manifest}>("manage",{runner,library,action,id,arg:{token:preview?.token,keep}});
 if(action==="migrationPreview")review(result);
 if(action==="organize"){review(undefined);await refresh()}
 }catch(e){fail(String(e))}finally{wait(false)}
 }
 return <div>
 {manifest?.folder?<><Deployment manifest={manifest}/><button disabled={busy} onClick={()=>act("openArchive")}><FolderOpen/>Open original package</button></>:<>
 <h3>Organize existing installation</h3>
 <p>Create a library copy from the tracked files available now. Review which files will stay in the runner before applying.</p>
 {!preview?<button disabled={busy} onClick={()=>act("migrationPreview")}>Preview migration</button>:<>
 <Deployment manifest={preview.manifest}/>
 <p>Leave any required documentation or license notices in the runner.</p>
 {Object.entries(preview.manifest.items).filter(([,v])=>["License","Documentation","Source"].includes(v.kind)).map(([f])=><label key={f}><input type="checkbox" disabled={busy} checked={preview.manifest.extras.includes(f)} onChange={e=>act("migrationPreview",e.target.checked?[...preview.manifest.extras,f]:preview.manifest.extras.filter(x=>x!==f))}/>Keep {f} in runner</label>)}
 <div className="actions"><button disabled={busy} onClick={()=>review(undefined)}>Cancel</button><button disabled={busy} onClick={()=>act("organize")}>Archive and apply</button></div></>}
 </>}
 {error&&<p role="alert">{error}</p>}</div>
}
export function Documents({runner,library,id,manifest,kind,readDocument}:ModProps&{readDocument?:(path:string)=>Promise<string>;kind:"readme"|"changes"|"license"}){
 const [doc,view]=useState(""),[error,fail]=useState("");
 const available=Object.entries(manifest?.items||{}).filter(([f,x])=>kind==="license"?x.kind==="License":x.kind==="Documentation"&&(/(^|\/)(changes|changelog|history)(\.|$)/i.test(f)===(kind==="changes")));
 async function read(path:string){
 fail("");view("");
 try{view(readDocument?await readDocument(path):await invoke<string>("manage",{runner,library,action:"document",id,arg:path}))}catch(e){fail(String(e))}
 }
 if(!available.length)return kind==="license"?<p>No bundled license documents recorded for this version.</p>:null;
 return <div className="docs"><h4>{kind==="changes"?"Bundled changelog":kind==="license"?"License notices":"Package documentation"}</h4>
 <div className="actions">{available.map(([f])=><button key={f} onClick={()=>read(f)}><FileText/>{f}</button>)}</div>
 {error&&<p role="alert">{error}</p>}
 {doc&&<article>{doc.split(/\r?\n/).map((line,n)=>/^#{1,6} /.test(line)?<h3 key={n}>{line.replace(/^#+ /,"")}</h3>:<div key={n}>{line||" "}</div>)}</article>}</div>
}

export function standaloneAsi(m?:Manifest){
 const a=m?.analysis;
 if(!m||!a||m.collection||m.prefix||a.external_only||a.installers.length||Object.keys(m.items).some(k=>/(^|\/)modvi(?:\.toml|-recipe\.json)$/i.test(k)))return "";
 const paths=Object.values(m.items).map(i=>i.destination).filter(Boolean);
 return paths.length===1&&/^(?::plugins\/)?[^/]+\.asi$/i.test(paths[0]!)?paths[0]!:"";
}
