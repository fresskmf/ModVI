import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {RefreshCw} from "lucide-react";
import type {Manifest} from "./Manifest";

type Evidence={name:string;kind:string;origin:string;line:string};
type Docs={sources:string[];errors:string[];evidence:Evidence[]};
type Status={installed:string;verified:boolean;missing:string[];off:boolean;luau:boolean;vice:boolean};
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
 const bundled=layout?.documents||[];
 const items:Evidence[]=[...layout?.evidence||[],...docs.evidence];
 const require=(name:string,origin:string,line:string)=>{
   if(!items.some(e=>e.name===name&&e.kind==="Required"))items.unshift({name,kind:"Required",origin,line});
 };
 if(layout?.script){
   require("VISE","Script layout","Loads scripts through the VISE plugin.");
   require("vise-luau.asi","Script layout","Enable this plugin and the script in the active profile.");
 }else if(layout?.requires_vise&&layout.reason.startsWith("Package recipe")){
   require("VISE","Package recipe","requires_vise = true");
 }
 const names=new Set(items.filter(e=>e.kind!=="Review").map(e=>e.name));
 if(layout?.plugin) names.add("VISE");
 if(!names.size)names.add("Native mods");
 const sources=[...bundled,...(remote?[tag,...docs.sources]:[])];
 function installed(name:string){
   if(name==="Native mods")return "Check in launcher";
   if(!["VISE","ViceHook","vise-luau.asi"].includes(name))return "Check manually";
   if(!status)return "Scan unavailable";
   if(name==="ViceHook")return status.vice?"DLL present":"DLL missing";
   if(name==="vise-luau.asi")return status.luau?"File present · Check profile":"Plugin missing";
   return status.off?"Proxy disabled":status.missing.length?"Missing "+status.missing.length+" core files":status.verified?"Verified "+status.installed:"Files present";
 }
 return <section className="dependencyInfo">
   <div className="line"><h3>Dependencies</h3><button disabled={loading} onClick={()=>retry(n=>n+1)}><RefreshCw/> Recheck</button></div>
   <small>{loading?"Reading GitHub documentation…":sources.length?"Reviewed · "+sources.join(" · "):"No supported instructions found. Review the deployment plan."}</small>
   {docs.errors.map(e=><p key={e} className="warn">{e}</p>)}
   {[...names].map(name=>{
     const evidence=items.filter(e=>e.name===name);
     const kinds=new Set(evidence.map(e=>e.kind));
     const declared=evidence.find(e=>e.origin==="modvi.toml"||e.origin==="Package recipe");
     const decision=declared?.kind||(kinds.size>1?"Conflicting evidence":evidence[0]?.kind)||(loading?"Checking…":name==="VISE"&&layout?.plugin?"Possible · ASI layout":"Undetermined");
     const local=installed(name);
     return <div className="dependencyRow" key={name}>
       <div className="line"><strong>{name}</strong><span>{decision}</span></div>
       <small className={/missing|disabled/i.test(local)?"warn":""}>Runner · {local}</small>
       {declared&&kinds.size>1&&<p className="warn">Instructions disagree with the declaration. Review before installing.</p>}
       {evidence.length>0&&<details><summary>Evidence · {evidence[0].origin}</summary>
       {evidence.map((e,i)=><p key={i}><b>{e.origin}</b> · {e.line}</p>)}</details>}
     </div>
   })}
   {items.filter(e=>e.kind==="Review").map((e,i)=><p key={i}>{e.origin} · {e.line}</p>)}
   <small>File checks cannot confirm which plugins are enabled. Documentation provides hints only.</small>
 </section>
}
