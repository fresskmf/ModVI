import {changed,previousFiles} from "./compareCollection";
import {invoke} from "@tauri-apps/api/core";
import {useState,useEffect} from "react";
import "./Collection.css";
export type FileRow={pack_rel:string;install_rel:string;sha256:string;size_bytes:number;preserve_if_exists:boolean};
export type Component={id:string;name:string;summary:string;version:string;category:string;requires_prompt_hub:boolean;optional_synergies:string[];hotkeys:string[];upstream?:{repo?:string};files:FileRow[]};
export type Catalog={repo:string;commit:string;pack_version:string;target_game_build:string;requires:{vise_min_version?:string};mods:Component[];missing:string[]};

export type Origin={repo:string;commit:string;component:Component;total:number;pack_version:string};
type Installed={source:string;builds?:{manifest?:{collection?:Origin}}[];name:string;pin:boolean;disabled:boolean;official?:unknown;manifest?:{collection?:Origin};files:Record<string,string>};
export function openCollection(repo:string){
 window.dispatchEvent(new CustomEvent("modvi-setup",{detail:"https://github.com/"+repo}));
}
export default function Collection({catalog:c,runner,library,back,install}:{catalog:Catalog;runner:string;library:string;back:()=>void;install:(ids:string[],expected:Record<string,string>)=>void}){
 const [existing,loaded]=useState<Record<string,Installed>>();
 const [problem,fail]=useState("");
 const [trusted,trust]=useState(false);
 useEffect(()=>{
   let live=true;
   invoke<{mods:Record<string,Installed>}>("manage",{runner,library,action:"list",id:"",arg:null}).then(model=>{if(live)loaded(model.mods)}).catch(e=>{if(live)fail(String(e))});
   return()=>{live=false};
 },[runner,library]);
 function current(m:Component){return existing?.[("collection:"+c.repo+"/"+m.id).toLowerCase()]}
 function upstream(m:Component){
   if(current(m)||!m.upstream?.repo)return;
   const url=m.upstream.repo.toLowerCase().replace(/\/$/,"");
   return Object.entries(existing||{}).find(([,row])=>row.source.split(" · ")[0].split("/releases")[0].toLowerCase().replace(/\/$/,"")===url);
 }
 function approvals(){
   const result:Record<string,string>=Object.create(null);
   for(const m of chosen){
     const old=current(m)?.manifest?.collection,base=upstream(m);
     if(old)result[m.id]=old.commit;
     else if(base)result[m.id]="variant:"+base[0];
   }
   return result;
 }
 function reason(m:Component){
   if(!existing)return "Checking library…";
   const row=current(m),base=upstream(m);
   if(row?.pin||base?.[1].pin)return "Pinned";
   if(row?.official||base?.[1].official)return "Personal build active";
   if(row&&(!row.manifest?.collection||!changed(row.manifest.collection,m)))return "Installed";
   if(base?.[1].builds?.some(v=>v.manifest?.collection?.commit===c.commit&&v.manifest.collection.component.id===m.id))return "Build already saved";
   const conflict=Object.entries(existing).find(([,other])=>other!==row&&other!==base?.[1]&&m.files.some(f=>/\.(asi|dll|luau|lua|ini)$/i.test(f.install_rel)&&!f.install_rel.includes("/scripts/lib/")&&Object.keys(other.files).some(k=>"bin/"+(k.startsWith(":")?k.slice(1):"mods/"+k).toLowerCase()===f.install_rel.toLowerCase())));
   if(conflict)return "File conflict · "+conflict[1].name;
   return "";
 }
 function step(next:boolean){
   trust(false);show(next);document.querySelector(".addmod")?.scrollTo(0,0)
 }
 const [selected,set]=useState<string[]>([]);
 const [query,search]=useState("");
 const [review,show]=useState(false);
 const chosen=c.mods.filter(m=>selected.includes(m.id));
 const prompt=chosen.some(m=>m.requires_prompt_hub);
 const missing=c.missing.filter(f=>prompt||!f.startsWith("PromptHub"));
 const rows=review?chosen:c.mods.filter(m=>[m.name,m.id,m.category,m.summary].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
 return <div className="collection">
 {problem&&<p role="alert">{problem}</p>}
 <div className="eyebrow">COLLECTION · {c.mods.length} COMPONENTS</div>
 <h3>{c.repo}</h3>
 <small>{c.pack_version} · {c.commit.slice(0,9)} · Game build {c.target_game_build||"unspecified"}{c.requires.vise_min_version&&" · VISE "+c.requires.vise_min_version+"+"}</small>
 {!review&&<input aria-label="Search collection" type="search" value={query} onChange={e=>search(e.target.value)} placeholder="Search components"/>}
 {review&&<p>Review the selected files and requirements. Existing managed settings are kept. No publisher installer will run.</p>}
 {missing.length>0&&<p className="warn">Check Frameworks before installation · {missing.join(", ")}</p>}
 {prompt&&<p>PromptHub · Shared VISE helpers stay in the runner when components are removed.</p>}
 {rows.map(m=><article key={m.id}>
 <label>{!review&&<input disabled={!!reason(m)} type="checkbox" checked={selected.includes(m.id)} onChange={e=>set(e.target.checked?[...selected,m.id]:selected.filter(v=>v!==m.id))}/>}
 <span><strong>{m.name}</strong>{reason(m)&&<small>{reason(m)}</small>}<small>{m.category} · v{m.version} · {m.files.length} files{m.requires_prompt_hub?" · PromptHub":""}</small></span></label>
 {current(m)?.manifest?.collection&&changed(current(m)!.manifest!.collection!,m)&&<p>Installed {current(m)?.manifest?.collection?.component.version} → {m.version} · Review changes</p>}
 {upstream(m)&&<p className="warn">Save as an alternate build of {upstream(m)?.[1].name}. The current version stays active. Switch on the Personal builds tab.</p>}
 {typeof m.upstream?.repo==="string"&&<p className="warn">Modified upstream build · {m.upstream.repo}. Check for an existing installation.</p>}
 <details open={review||undefined}><summary>Details and files</summary><p>{m.summary}</p>
 {m.hotkeys.length>0&&<p>Controls · {m.hotkeys.join(" · ")}</p>}
 {m.optional_synergies.length>0&&<p>Optional companions · {m.optional_synergies.join(", ")}</p>}
 {m.files.map(f=><code key={f.pack_rel}>{f.install_rel.startsWith("bin/")?f.install_rel.slice(4):"Library only · "+f.install_rel}{f.preserve_if_exists?" · Keep existing":current(m)?.manifest?.collection?.component.files.some(b=>b.install_rel===f.install_rel&&b.sha256===f.sha256)?" · Unchanged":current(m)?" · Add or replace":""}</code>)}
 {previousFiles(current(m)?.manifest?.collection||undefined,m).map(f=><code key={"old"+f.pack_rel}>{f.install_rel} · {f.preserve_if_exists?"Keep setting":"Remove from deployment"}</code>)}</details>
 </article>)}
 {!rows.length&&<p>No matching components.</p>}
 {review&&<label><input type="checkbox" checked={trusted} onChange={e=>trust(e.target.checked)}/>I trust these files, backed up the runner and closed the game and launcher.</label>}
 <div className="collectionBar"><button onClick={()=>review?step(false):back()}>Back</button><strong>{chosen.length} selected</strong>
 {!review&&<button className="primary" disabled={!chosen.length} onClick={()=>step(true)}>Review selection</button>}
 {review&&<button className="primary" disabled={!trusted||!!missing.length||!chosen.length} onClick={()=>install(selected,approvals())}>Download, verify and install</button>}
 </div></div>
}
