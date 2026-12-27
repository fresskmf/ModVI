import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {RefreshCw} from "lucide-react";
import type {Manifest} from "./Manifest";

type Evidence={name:string;kind:string;origin:string;line:string};
type Docs={sources:string[];errors:string[];evidence:Evidence[]};
type Status={installed:string;verified:boolean;missing:string[];off:boolean;vice:boolean};
const cache=new Map<string,Promise<Docs>>();
const empty:Docs={sources:[],errors:[],evidence:[]};

export default function Dependencies({source,manifest,runner}:{source:string;manifest?:Manifest;runner:string}){
 const [repo,tag]=source.split(" · ");
 const link=repo.split("/releases")[0].replace(/\/$/,"");
 const remote=!!tag&&/^https:\/\/github\.com\/[^/]+\/[^/]+$/i.test(link);
 const [docs,set]=useState<Docs>(empty),[status,scan]=useState<Status>();
 const [attempt,retry]=useState(0),[loading,busy]=useState(false);
 useEffect(()=>{
   let alive=true;
   set(empty);scan(undefined);busy(remote);
   invoke<Status>("framework_status",{runner}).then(s=>{if(alive)scan(s)}).catch(()=>{});
   if(remote){
     const key=link+"@"+tag;
     const request=(!attempt&&cache.get(key))||invoke<Docs>("dependency_docs",{link,tag});
     cache.set(key,request);
     request.then(r=>{if(alive)set(r)}).catch(e=>{cache.delete(key);if(alive)set({...empty,errors:[String(e)]})}).finally(()=>{if(alive)busy(false)});
   }
   return()=>{alive=false};
 },[link,tag,runner,attempt,remote]);
 const layout=manifest?.analysis;
 const items=[...docs.evidence];
 if(layout?.script)items.unshift({name:"VISE",kind:"Required",origin:"Script layout",line:"Check that vise-luau.asi and the script are enabled for this profile."});
 else if(layout?.requires_vise&&layout.reason.startsWith("Package recipe")){
   items.unshift({name:"VISE",kind:"Required",origin:"Package recipe",line:"requires_vise = true"});
 }
 return <section className="dependencyInfo">
   <div className="line"><h3>Dependencies</h3><button disabled={loading} onClick={()=>retry(n=>n+1)}><RefreshCw/> Recheck</button></div>
   <small>{loading?"Reading GitHub documentation…":remote?[tag,...docs.sources].join(" · "):"No tagged GitHub source. Review the bundled instructions."}</small>
   {docs.errors.map(e=><p key={e} className="warn">{e}</p>)}
   {["Native mods","VISE","ViceHook"].map(name=>{
     const evidence=items.filter(e=>e.name===name);
     const kinds=new Set(evidence.map(e=>e.kind));
     const inferred=name==="VISE"&&layout?.plugin;
     const decision=kinds.size>1?"Conflicting evidence":evidence[0]?.kind||(loading?"Checking…":inferred?"Possible · ASI layout":"Unknown");
     const local=name==="Native mods"?"Check in launcher":!status?"Scan unavailable":name==="ViceHook"?(status.vice?"DLL present":"DLL absent"):status.off?"Proxy disabled":status.missing.length?"Missing "+status.missing.length+" core files":status.verified?"Verified "+status.installed:"Files present";
     return <div className="dependencyRow" key={name}>
       <div className="line"><strong>{name}</strong><span>{decision}</span></div>
       <small>{local}</small>
       {evidence.map((e,i)=><p key={i}><b>{e.origin}</b> · {e.line}</p>)}
     </div>
   })}
   {items.filter(e=>e.kind==="Review").map((e,i)=><p key={i}>{e.origin} · {e.line}</p>)}
   <small>English documentation hints and file checks only. Review unknowns with the author. ModVI never installs a dependency from text.</small>
 </section>
}
