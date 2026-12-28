import {asiAdvice,viseVersions} from "./asiAdvice";
import {useEffect,useState,useRef} from "react";
import {invoke} from "@tauri-apps/api/core";
import {RefreshCw} from "lucide-react";
import type {Manifest} from "./Manifest";

type Evidence={name:string;kind:string;origin:string;line:string};
type Docs={sources:string[];errors:string[];evidence:Evidence[]};
type Status={installed:string;verified:boolean;missing:string[];off:boolean;luau:boolean;vice:boolean};
const cache=new Map<string,Promise<Docs>>();
const empty:Docs={sources:[],errors:[],evidence:[]};

export default function Dependencies({source,manifest,runner,chooseLoader,refreshId=0}:{chooseLoader?:(loader:string)=>void;refreshId?:number;source:string;manifest?:Manifest;runner:string}){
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
 },[link,tag,runner,attempt,remote,refreshId]);
 const layout=manifest?.analysis;
 const bundled=layout?.documents||[];
 const evidenceLines=[...layout?.evidence||[],...docs.evidence];
 const items:Evidence[]=evidenceLines.filter(e=>e.kind!=="Destination"&&e.kind!=="Version");
 const require=(name:string,origin:string,line:string)=>{
   if(!items.some(e=>e.name===name&&e.kind==="Required"))items.unshift({name,kind:"Required",origin,line});
 };
 if(layout?.script){
   require("VISE","Script layout","Loads scripts through the VISE plugin.");
   require("vise-luau.asi","Script layout","Enable this plugin and the script in the active profile.");
 }else if(layout?.requires_vise&&layout.reason.startsWith("Package recipe")){
   require("VISE","Package recipe","requires_vise = true");
 }
 const alternatives=items.filter(e=>e.kind==="Alternative");
 const required=(name:string)=>items.some(e=>e.name===name&&e.kind==="Required");
 const {target,citations,conflict}=asiAdvice(layout?.loose_asi||"",evidenceLines);
 const tried=useRef<Manifest|undefined>(undefined);
 const ready=!remote||docs!==empty;
 useEffect(()=>{
   if(!ready||loading||!chooseLoader||!target||layout?.loader||tried.current===manifest)return;
   tried.current=manifest;
   chooseLoader(target);
 },[ready,loading,chooseLoader,target,layout?.loader,manifest]);
 const versions=viseVersions(evidenceLines,status?.verified?status.installed:undefined);
 const viseReady=status?.verified&&!status.off&&!status.missing.length;
 let recommendation=target;
 if(!target&&!loading&&!conflict){
   if(viseReady&&(required("VISE")||alternatives.length&&!required("ViceHook")))recommendation="plugins";
   else if(status?.vice&&!status.verified&&!status.installed&&(required("ViceHook")||alternatives.length&&!required("VISE")))recommendation="mods";
 }
 const chooser=!!chooseLoader;
 const names=new Set(items.filter(e=>e.kind!=="Review"&&e.kind!=="Alternative").map(e=>e.name));
 if(chooser||alternatives.length){names.add("VISE");names.add("ViceHook")}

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
   {(chooser||alternatives.length>0)&&<div className="asiChoice">
    <strong>{alternatives.length&&!conflict?"ASI loader · Choose one":"ASI destination"}</strong>
    {alternatives.filter((e,i)=>alternatives.findIndex(a=>a.origin===e.origin)===i).map((e,i)=><details key={i}><summary>{e.origin} · Loader instructions</summary><p>{e.line}</p></details>)}
    {chooser&&<>
      {citations.map((e,i)=><details key={i}><summary>{e.origin} · Destination instructions</summary><p>{e.line}</p></details>)}
      {manifest&&Object.values(manifest.items).filter(i=>i.destination).length>1&&<small>The ASI and matching settings move together.</small>}
      <p>{conflict?"Conflicting instructions. Review the source before choosing.":target?citations.length?"Folder specified in the installation instructions.":"Suggested from the required loader.":recommendation?"Suggested from the author’s instructions and runner files.":"Check the author’s instructions before choosing a folder."}</p>
      <div className="loaderOptions">{["plugins","mods"].map(dir=><button key={dir} aria-pressed={layout?.loader===dir} onClick={()=>chooseLoader?.(dir)}>
       <strong>{dir==="plugins"?"VISE":"ViceHook / native"}</strong><small>{dir}/ {recommendation===dir?"· Recommended":""}</small></button>)}</div>
      {layout?.loader&&target&&layout.loader!==target&&<p className="warn">Override active · Instructions suggest {target}/.</p>}
      <small>VISE can bundle ViceHook.dll. Its presence alone does not confirm a separate loader.</small>
    </>}
   </div>}
   {[...names].map(name=>{
     const evidence=items.filter(e=>e.name===name);
     const kinds=new Set(evidence.map(e=>e.kind));
     const declared=evidence.find(e=>e.origin==="modvi.toml"||e.origin==="Package recipe");
     const decision=declared?.kind||(alternatives.length&&!conflict&&["VISE","ViceHook"].includes(name)?"One of two":null)||(kinds.size>1?"Conflicting evidence":evidence[0]?.kind)||(loading?"Checking…":name==="VISE"&&layout?.plugin?"Possible · ASI layout":"Undetermined");
     const local=installed(name);
     return <div className="dependencyRow" key={name}>
       <div className="line"><strong>{name}</strong><span>{decision}</span></div>
       <small className={/missing|disabled/i.test(local)?"warn":""}>Runner · {local}</small>{name==="VISE"&&versions&&<p className={versions.includes("Below")?"warn":""}>{versions}</p>}
       {declared&&kinds.size>1&&<p className="warn">Instructions disagree with the declaration. Review before installing.</p>}
       {evidence.length>0&&<details><summary>Evidence · {evidence[0].origin}</summary>
       {evidence.map((e,i)=><p key={i}><b>{e.origin}</b> · {e.line}</p>)}</details>}
     </div>
   })}
   {items.filter(e=>e.kind==="Review").map((e,i)=><p key={i}>{e.origin} · {e.line}</p>)}
   <small>File checks cannot confirm which plugins are enabled. Documentation provides hints only.</small>
 </section>
}
