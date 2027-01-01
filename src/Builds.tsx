import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";

type Catalog={active:string;original:string;options:string[];dev?:string;folder?:string};
type Plan={choice:string;token:string;from:string;files:string[]};
type Props={runner:string;library:string;id:string;changed:()=>Promise<void>};

export default function Builds({runner,library,id,changed}:Props){
 const [catalog,set]=useState<Catalog>(),[plan,review]=useState<Plan>();
 const [busy,wait]=useState(false),[error,fail]=useState(""),[message,say]=useState("");
 const [settings,separate]=useState(true);
 const [pending,choose]=useState<{path:string;remember:boolean}>();
 const [name,setName]=useState(""),[version,setVersion]=useState("");
 function start(path:string,remember=false){
   fail("");say("");setName("");setVersion("");choose({path,remember})
 }
 async function browse(archive:boolean,remember=false){
   try{
     const path=await invoke<string|null>("build_folder",{archive});
     if(path)start(path,remember)
   }catch(e){fail(String(e))}
 }
 useEffect(()=>{
   const drop=(event:Event)=>{
     const paths=(event as CustomEvent<string[]>).detail;
     if(busy||plan||pending){fail("Finish or cancel the current review before dropping another build.");return}
     if(paths.length!==1){fail("Drop a single ZIP or folder.");return}
     start(paths[0])
   };
   window.addEventListener("modvi-build-drop",drop);
   return()=>window.removeEventListener("modvi-build-drop",drop)
 },[busy,plan,pending]);
 const call=<T,>(action:string,data={})=>invoke<T>("shared_library",{action,library,paths:[runner],arg:{target:runner,id,...data}});
 useEffect(()=>{
   let live=true;
   set(undefined);choose(undefined);review(undefined);fail("");say("");
   call<Catalog>("buildList").then(c=>{if(live)set(c)}).catch(e=>{if(live)fail(String(e))});
   return()=>{live=false}
 },[library,runner,id]);
 async function perform(action:string,choice?:string){
   wait(true);fail("");say("");
   try{
     if(action==="buildOpen"){await call(action);return}
     if(action==="buildPreview"){
       review({...await call<Plan>(action,{choice,settings}),choice:choice!});
       return;
     }
     if(action==="buildLink"){
       if(!pending)return;
       await call(action,{...pending,name,version});
       choose(undefined);
       say("Build saved for matching installations. Active files unchanged.");
     }else if(plan){
       await call(action,{choice:plan.choice,token:plan.token,settings});
       say("Build switched on this runner.");
     }
     review(undefined);
     set(await call<Catalog>("buildList"));
     await changed();
   }catch(e){review(undefined);fail(String(e))}finally{wait(false)}
 }
 return <section className="buildPanel">
   <h2>Personal builds</h2>
   <p>Import a packaged fork once. Choose one active build per runner. Updates cannot overwrite an active personal build.</p>
   <code>{runner}</code>
   {error&&<p role="alert">{error}</p>}
   {message&&<p role="status">{message}</p>}
   {catalog&&pending&&<div className="buildImport">
     <h3>{pending.remember?"Link build folder":"Import personal build"}</h3>
     <code>{pending.path}</code>
     <div className="buildFields">
       <label>Build name<input value={name} maxLength={48} placeholder="My fork" onChange={e=>setName(e.target.value)}/></label>
       <label>Version<input value={version} maxLength={48} placeholder="1.0-local.1" onChange={e=>setVersion(e.target.value)}/></label>
     </div>
     <p>Both fields are optional. ModVI saves a copy in this mod’s personal folder. {pending.remember?"The folder path is saved for manual refresh.":"You can move the source after saving."} This does not activate the build.</p>
     <div className="line"><button disabled={busy} onClick={()=>{choose(undefined);fail("")}}>Cancel</button><button disabled={busy} className="primary" onClick={()=>perform("buildLink")}>Save to library</button></div>
   </div>}
   {catalog&&!pending&&!plan&&<>
     <div className="buildImport">
       <strong>Drop a ZIP or folder here</strong>
       <p>Use the compiled package with its original file layout. Link a development output folder to refresh it later.</p>
       <div className="line"><button className="primary" disabled={busy} onClick={()=>browse(true)}>Import ZIP</button>
       <button disabled={busy} onClick={()=>browse(false)}>Import folder</button>
       <button disabled={busy} onClick={()=>browse(false,true)}>Link folder</button>
       {catalog.dev&&<button disabled={busy} onClick={()=>start(catalog.dev!,true)}>Refresh build</button>}</div>
       {catalog.dev&&<code>Linked · {catalog.dev}</code>}
     </div>
     {catalog.folder&&<div className="buildRow"><code>{catalog.folder}</code><button disabled={busy} onClick={()=>perform("buildOpen")}>Open builds folder</button></div>}
     {[...new Set([catalog.original,...catalog.options,catalog.active])].map(choice=><div className="buildRow" key={choice}>
       <div><strong>{choice===catalog.original?"Original":choice}</strong>{choice===catalog.original&&<small>{choice}</small>}</div>
       {choice===catalog.active?<b>Active</b>:<button disabled={busy} onClick={()=>perform("buildPreview",choice)}>Review switch</button>}
     </div>)}
     <label><input type="checkbox" disabled={busy} checked={settings} onChange={e=>separate(e.target.checked)}/> Save separate settings for existing matching plugin INI files</label>

   </>}
   {plan&&<>
     <h3>Review switch</h3>
     <p>{plan.from} → {plan.choice}</p>
     {plan.files.map((f,i)=><code key={i}>{f}</code>)}
     <p>Close the game and runner first. Only switch to a build you trust. Other runners keep their current build.</p>
     <div className="line"><button disabled={busy} onClick={()=>review(undefined)}>Cancel</button>
     <button disabled={busy} className="primary" onClick={()=>perform("buildApply")}>Apply switch</button></div>
   </>}
   {busy&&<progress/>}
 </section>
}
