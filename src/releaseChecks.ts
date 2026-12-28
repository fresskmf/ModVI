import {invoke} from "@tauri-apps/api/core";

export type Release = {
  checkedAt:number;
  tag_name:string;
  body:string|null;
  relation:"newer"|"older"|"current"|"review";
  assets:{name:string;id:number;digest?:string|null}[];
};

const cache = new Map<string,{until:number;value:Promise<Release>}>();
export function checkRelease(link:string, installed:string, beta=false, force=false) {
  const key=JSON.stringify([link,installed,beta]);
  const cached=cache.get(key);
  if(!force && cached && cached.until>Date.now()) return cached.value;
  const value=invoke<Release>("check_release",{link,beta,installed})
    .then(release=>({...release,checkedAt:Date.now()}));
  cache.set(key,{until:Date.now()+3600000,value});
  value.catch(()=>{if(cache.get(key)?.value===value) cache.delete(key)});
  return value;
}

export function labelFor(r:Release) {
  if(r.relation==="older")return "Installed version is newer";
  if(r.relation==="current")return "Up to date";
  if(!r.assets.length)return "No supported ZIP";
  return r.relation==="review" ? "Compare tags manually" : "Available · "+r.tag_name;
}
