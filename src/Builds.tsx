import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";

type Catalog={active:string;original:string;options:string[];dev?:string};
type Plan={choice:string;token:string;from:string;files:string[]};
type Props={runner:string;library:string;id:string;changed:()=>Promise<void>};

export default function Builds({runner,library,id,changed}:Props){
 const [catalog,set]=useState<Catalog>(),[plan,review]=useState<Plan>();
 const [busy,wait]=useState(false),[error,fail]=useState(""),[message,say]=useState("");
 const [settings,separate]=useState(true);
 const call=<T,>(action:string,data={})=>invoke<T>("shared_library",{action,library,paths:[runner],arg:{target:runner,id,...data}});
 useEffect(()=>{
   let live=true;
   set(undefined);review(undefined);fail("");say("");
   call<Catalog>("buildList").then(c=>{if(live)set(c)}).catch(e=>{if(live)fail(String(e))});
   return()=>{live=false}
 },[library,runner,id]);
 async function perform(action:string,choice?:string){
   wait(true);fail("");say("");
   try{
     if(action==="buildPreview"){
       review({...await call<Plan>(action,{choice,settings}),choice:choice!});
       return;
     }
     if(action==="buildLink"){
       const path=choice||await invoke<string|null>("build_folder");
       if(!path)return;
       await call(action,{path});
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
   <p>Link packaged output once. Choose one active build per runner. Updates cannot overwrite an active personal build.</p>
   <code>{runner}</code>
   {error&&<p role="alert">{error}</p>}
   {message&&<p role="status">{message}</p>}
   {catalog&&!plan&&<>
     {[...new Set([catalog.original,...catalog.options,catalog.active])].map(choice=><div className="buildRow" key={choice}>
       <div><strong>{choice===catalog.original?"Original":choice}</strong>{choice===catalog.original&&<small>{choice}</small>}</div>
       {choice===catalog.active?<b>Active</b>:<button disabled={busy} onClick={()=>perform("buildPreview",choice)}>Review switch</button>}
     </div>)}
     <label><input type="checkbox" disabled={busy} checked={settings} onChange={e=>separate(e.target.checked)}/> Save separate settings for existing matching plugin INI files</label>
     <p>Choose a folder containing only this mod’s packaged files, with their install layout. Refresh saves a new revision when files change.</p>
     <div className="line"><button disabled={busy} onClick={()=>perform("buildLink")}>Link folder</button>
     {catalog.dev&&<button disabled={busy} onClick={()=>perform("buildLink",catalog.dev)}>Refresh build</button>}</div>
     {catalog.dev&&<code>{catalog.dev}</code>}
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
