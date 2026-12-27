import type {Catalog,Component,Origin} from "./Collection";

export function changed(old:Origin,m:Component){
 const before=old.component;
 if(before.version!==m.version||before.files.length!==m.files.length)return true;
 return m.files.some(f=>!before.files.some(b=>b.install_rel===f.install_rel&&b.sha256.toLowerCase()===f.sha256.toLowerCase()))
}
export function updateLabel(old:Origin,c:Catalog){
 const m=c.mods.find(m=>m.id===old.component.id);
 if(!m)return "Component missing from catalog · Review";
 if(!changed(old,m))return "";
 return m.version===old.component.version?"Files changed · "+m.version:"Review "+old.component.version+" → "+m.version;
}
export function previousFiles(origin:Origin|undefined,next:Component){
 return origin?.component.files.filter(f=>!next.files.some(n=>n.install_rel===f.install_rel))||[];
}
