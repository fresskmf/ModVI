import test from "node:test";
import assert from "node:assert/strict";
import {reconcile,read,publish,mark,prune} from "../src/notices.ts";

const row={id:"v1",page:"Updates",title:"Demo v1"};
test("rechecking preserves read status and time, a new version is unread",()=>{
 const initial=reconcile([],"mod:demo",[row],1);
 initial[0].read=true;
 assert.deepEqual(reconcile(initial,"mod:demo",[row],2),initial);
 assert.equal(reconcile(initial,"mod:demo",[{...row,id:"v2"}],3)[0].read,false);
 assert.deepEqual(reconcile(initial,"mod:demo",[],4),[]);
});
test("notifications are scoped, dismissible and pruned when mods disappear",()=>{
 const storage=new Map();
 globalThis.localStorage={getItem:key=>storage.get(key),setItem:(key,value)=>storage.set(key,value)};
 globalThis.window=new EventTarget();
 publish("a","mod:demo",[row]);
 publish("b","mod:demo",[row]);
 publish("a","changes",[{...row,page:"Changes"}]);
 mark("a",row.id,"mod:demo");
 assert.equal(read("b")[0].read,false);
 assert.equal(read("a").filter(n=>n.read).length,1);
 prune("a","mod:",[]);
 assert.equal(read("a")[0].group,"changes");
 mark("a");
 assert.ok(read("a").every(n=>n.read));
 storage.set("modvi.inbox.a","bad data");
 assert.deepEqual(read("a"),[]);
});
