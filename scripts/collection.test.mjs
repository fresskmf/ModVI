import test from "node:test";
import assert from "node:assert/strict";
import {changed,updateLabel,previousFiles} from "../src/compareCollection.ts";
const file={install_rel:"bin/scripts/one.luau",sha256:"abc"};
const component={id:"one",version:"1.0",files:[file]};
const old={component,commit:"old"};
test("only installed components trigger updates",()=>{
 assert.equal(updateLabel(old,{commit:"new",mods:[component,{id:"another"}]}),"");
 assert.equal(changed(old,{...component,version:"2.0"}),true);
 assert.match(updateLabel(old,{mods:[]}),/missing/);
});
test("changed same-version payloads and removals need review",()=>{
 assert.match(updateLabel(old,{mods:[{...component,files:[{...file,sha256:"def"}]}]}),/Files changed/);
 assert.deepEqual(previousFiles(old,{files:[]}),[file]);
 assert.equal(changed(old,{...component,files:[{...file,sha256:"ABC"}]}),false);
});
