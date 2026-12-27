import {useState} from "react";
import "./Collection.css";
export type FileRow={pack_rel:string;install_rel:string;sha256:string;size_bytes:number;preserve_if_exists:boolean};
export type Component={id:string;name:string;summary:string;version:string;category:string;requires_prompt_hub:boolean;optional_synergies:string[];hotkeys:string[];upstream?:{repo?:string};files:FileRow[]};
export type Catalog={repo:string;commit:string;pack_version:string;target_game_build:string;requires:{vise_min_version?:string};mods:Component[];missing:string[]};

export default function Collection({catalog:c,back}:{catalog:Catalog;back:()=>void}){
 const [selected,set]=useState<string[]>([]);
 const [query,search]=useState("");
 const [review,show]=useState(false);
 const chosen=c.mods.filter(m=>selected.includes(m.id));
 const prompt=chosen.some(m=>m.requires_prompt_hub);
 const missing=c.missing.filter(f=>prompt||!f.startsWith("PromptHub"));
 const rows=review?chosen:c.mods.filter(m=>[m.name,m.id,m.category,m.summary].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
 return <div className="collection">
 <div className="eyebrow">COLLECTION · {c.mods.length} COMPONENTS</div>
 <h3>{c.repo}</h3>
 <small>{c.pack_version} · {c.commit.slice(0,9)} · Game build {c.target_game_build||"unspecified"}{c.requires.vise_min_version&&" · VISE "+c.requires.vise_min_version+"+"}</small>
 {!review&&<input aria-label="Search collection" type="search" value={query} onChange={e=>search(e.target.value)} placeholder="Search components"/>}
 {review&&<p>Review the selected files and requirements. Existing managed settings are kept. No publisher installer will run.</p>}
 {missing.length>0&&<p className="warn">Check Frameworks before installation · {missing.join(", ")}</p>}
 {prompt&&<p>PromptHub · Shared VISE helpers stay in the runner when components are removed.</p>}
 {rows.map(m=><article key={m.id}>
 <label>{!review&&<input type="checkbox" checked={selected.includes(m.id)} onChange={e=>set(e.target.checked?[...selected,m.id]:selected.filter(v=>v!==m.id))}/>}
 <span><strong>{m.name}</strong><small>{m.category} · v{m.version} · {m.files.length} files{m.requires_prompt_hub?" · PromptHub":""}</small></span></label>
 {m.upstream?.repo&&<p className="warn">Modified upstream build · {m.upstream.repo}. Check for an existing installation.</p>}
 <details open={review||undefined}><summary>Details and files</summary><p>{m.summary}</p>
 {m.hotkeys.length>0&&<p>Controls · {m.hotkeys.join(" · ")}</p>}
 {m.optional_synergies.length>0&&<p>Optional companions · {m.optional_synergies.join(", ")}</p>}
 {m.files.map(f=><code key={f.pack_rel}>{f.install_rel.startsWith("bin/")?f.install_rel.slice(4):"Library only · "+f.install_rel}{f.preserve_if_exists?" · Keep existing":""}</code>)}</details>
 </article>)}
 {!rows.length&&<p>No matching components.</p>}
 <div className="collectionBar"><button onClick={()=>review?show(false):back()}>Back</button><strong>{chosen.length} selected</strong>
 {!review&&<button className="primary" disabled={!chosen.length} onClick={()=>show(true)}>Review selection</button>}
 </div></div>
}
