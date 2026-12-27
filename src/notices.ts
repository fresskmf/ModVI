export type Target="Changes"|"Updates"|"Frameworks"|"Inventory";
export type Item={id:string;title:string;page:Target};
export type Notice=Item&{read:boolean;time:number;group:string};
export function reconcile(old:Notice[],group:string,items:Item[],time:number){
 const seen=new Map(old.filter(n=>n.group===group).map(n=>[n.id,n]));
 const next=items.map(item=>{
   const prior=seen.get(item.id);
   return prior&&prior.title===item.title?prior:{...item,group,time,read:false};
 });
 return [...next,...old.filter(n=>n.group!==group)].sort((a,b)=>b.time-a.time).slice(0,100);
}
const event="modvi-inbox";
export function read(scope:string):Notice[]{
 try{
   const list=JSON.parse(localStorage.getItem("modvi.inbox."+scope)||"[]");
   return Array.isArray(list)?list.filter(n=>n&&typeof n.title==="string"&&typeof n.time==="number"&&["Changes","Updates","Frameworks","Inventory"].includes(n.page)):[];
 }catch{return []}
}
function write(scope:string,list:Notice[]){
 const key="modvi.inbox."+scope;
 const text=JSON.stringify(list);
 if(text===localStorage.getItem(key))return;
 try{localStorage.setItem(key,text)}catch{return}
 window.dispatchEvent(new Event(event));
}
export function publish(scope:string,group:string,items:Item[]){
 write(scope,reconcile(read(scope),group,items,Date.now()));
}
export function mark(scope:string,id?:string,group?:string){
 write(scope,read(scope).map(n=>!id||(n.id===id&&n.group===group)?{...n,read:true}:n));
}
export function subscribe(fn:()=>void){
 window.addEventListener(event,fn);
 return ()=>window.removeEventListener(event,fn);
}

export function prune(scope:string,prefix:string,groups:string[]){
 write(scope,read(scope).filter(n=>!n.group.startsWith(prefix)||groups.includes(n.group)));
}
