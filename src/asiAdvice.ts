type Evidence = {name:string;kind:string;origin:string;line:string};

export function asiAdvice(file:string, evidence:Evidence[]) {
 const name=file.toLowerCase().split("/").pop();
 const dirs=new Set<string>();
 const citations:Evidence[]=[];
 for(const e of evidence){
   if(!name||e.kind!=="Destination")continue;
   const text=e.line.toLowerCase().replace(/[`*"]/g,"").replace(/\\/g,"/");
   const words=text.split(/[\s,;]+/);
   if(!words.includes(name)||/\b(no|not|never|avoid|without|instead|remove|delete|uninstall|except|if|don't|or)\b/.test(text))continue;
   const match=text.match(/\b(?:copy|extract|put|move|place|install)\s+(.+?)\s+(?:into|to|in|under)\s+((?:[\w’' -]+\s+)?(?:[\w.-]+\/)*)(plugins|mods)\/?(?=[\s.,;:]|$)/);
   if(!match||!match[1].split(/[\s,;]+/).includes(name)||/\.\.\/|(?:plugins|mods)\//.test(match[2]))continue;
   dirs.add(match[3]);citations.push(e);
 }
 const required=(n:string)=>evidence.some(e=>e.kind==="Required"&&e.name===n);
 const either=evidence.some(e=>e.kind==="Alternative");
 const framework=required("VISE")?"plugins":required("ViceHook")?"mods":"";
 const target=dirs.size===1?[...dirs][0]:"";
 const conflict=dirs.size>1||required("VISE")&&required("ViceHook")||
   !!(target&&framework&&target!==framework&&!either)||
   evidence.some(e=>["VISE","ViceHook"].includes(e.name)&&e.kind==="Not required");
 return {citations,conflict,target:conflict||either?"":target||framework};
}

export function viseVersions(evidence:Evidence[],installed?:string){
 const versions=new Map<string,string>();
 for(const e of evidence.filter(e=>e.name==="VISE"&&["Required","Version"].includes(e.kind))){
   for(const match of e.line.replace(/[`*]/g,"").matchAll(/\bv?(\d+\.\d+\.\d+)\+?\s+(minimum|recommended)\b/gi)){
     const label=match[2].toLowerCase();
     if(versions.has(label)&&versions.get(label)!==match[1])return "Conflicting VISE versions · Check instructions";
     versions.set(label,match[1]);
   }
 }
 if(!versions.size)return "";
 const current=installed?.match(/^v?(\d+\.\d+\.\d+)$/i)?.[1];
 function below(label:string){
   const v=versions.get(label);
   if(!current||!v)return false;
   const parts=v.split(".");
   return (current.split(".").map((n,i)=>Number(n)-Number(parts[i])).find(n=>n!==0)??0)<0;
 }
 return [...versions].map(([label,v])=>label+" v"+v).join(" · ")+(below("minimum")?" · Below minimum":below("recommended")?" · Below recommendation":"");
}
