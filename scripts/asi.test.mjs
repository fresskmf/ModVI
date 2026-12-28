import test from "node:test";
import assert from "node:assert/strict";
import {asiAdvice,viseVersions} from "../src/asiAdvice.ts";

const line=text=>({name:"ASI",kind:"Destination",origin:"README",line:text});
const required={name:"VISE",kind:"Required",origin:"README",line:"Requires VISE"};
const pair=line("2. Extract `Example.asi` and `Example.ini` into your host's `plugins/` folder.");
test("paired ASI instructions and release notes agree",()=>{
 const result=asiAdvice("Example.asi",[pair,line("Download the ZIP and extract Example.asi and Example.ini into the host **plugins/** folder.")]);
 assert.equal(result.target,"plugins");
 assert.equal(result.citations.length,2);
 assert.equal(asiAdvice("Example.asi",[required]).target,"plugins");
});
test("other plugins, negation, ambiguous paths and conflicts cannot pick a loader",()=>{
 const mods=line("Place Example.asi in mods/");
 for(const docs of [[line("Copy Other.asi to plugins")],[line("Never put Example.asi into plugins")],[line("Copy Example.asi to plugins/other")],[line("Copy Example.asi to ../plugins/")],[pair,mods],[mods,required],[{...required,kind:"Alternative"}]]){
   assert.equal(asiAdvice("Example.asi",docs).target,"");
 }
 assert.equal(asiAdvice("Example.asi",[mods]).target,"mods");
});
test("version guidance compares components numerically",()=>{
 const docs=[{...required,line:"VISE loader (`v1.2.0+` recommended; `v1.1.0+` minimum, ABI 1.10+)"}];
 assert.match(viseVersions(docs,"v1.1.0"),/Below recommendation/);
 assert.match(viseVersions(docs,"v1.0.9"),/Below minimum/);
 assert.doesNotMatch(viseVersions(docs,"v1.10.0"),/Below/);
});
