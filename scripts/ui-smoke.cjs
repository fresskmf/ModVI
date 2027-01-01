const {chromium}=require('playwright-core'),path=require('path'),assert=require('node:assert');
(async()=>{
const browser=await chromium.launch({channel:'msedge',headless:true});
try{
const p=await browser.newPage({viewport:{width:1220,height:800}});
const errors=[];
p.on('pageerror',e=>errors.push(e.message));
await p.route('**/*',route=>{
 const url=new URL(route.request().url());
 if(url.host!=='modvi.test')return route.abort();
 return route.fulfill({path:path.resolve('dist','.'+(url.pathname==='/'?'/index.html':url.pathname))});
});
await p.addInitScript(()=>{
 window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:()=>{}};window.isTauri=true;
 window.__TAURI_INTERNALS__={transformCallback:fn=>{window.handlers??=[];return window.handlers.push(fn)},unregisterCallback:()=>{},metadata:{currentWindow:{label:"main"},currentWebview:{label:"main"}},invoke:async(cmd,args)=>{
 if(cmd==="plugin:event|listen"&&args.event==="tauri://drag-drop")window.sendDrop=window.handlers[args.handler-1];
 if(cmd.startsWith("plugin:"))return 1;
 if(cmd==="drop_package"){window.dropCount=(window.dropCount||0)+1;cmd="inspect_local"}
 if(cmd==="install_vise"){window.setupTarget=args.runner;return "Canceled."}
 if(args?.runner==="Test Tequila"&&cmd==="framework_status")return {core:!!window.core,native:false,luau:false,vice:false,off:false,total:1,verified:false,installed:"",missing:window.core?[]:["vise_core.dll"]};
 if(args?.runner==="Test Tequila"&&cmd==="inspect_local")return {token:42,runner:args.runner,shared:[],kept:[],receipt:{source:"Garage.zip",files:["Garage.dll"],bytes:8},manifest:{analysis:{reason:"Native mod",installers:[]},prefix:"",root:"",items:{"Garage.dll":{kind:"Plugin",destination:"Garage.dll",selectable:true}}}};
 if(cmd==="github_release")return {tag_name:"v1",assets:[{id:7,size:12,name:"Demo.zip"}]};
 if(cmd==="dependency_docs"&&args.link.endsWith("/pair"))return {sources:["README"],errors:[],evidence:[
   {name:"ASI",kind:"Destination",origin:"README",line:"Extract Demo.asi and Demo.ini into your host's plugins/ folder."},
   {name:"VISE",kind:"Required",origin:"README",line:"VISE loader (v1.2.0+ recommended; v1.1.0+ minimum)"}]};
 if(cmd==="dependency_docs")return {sources:["README"],errors:[],evidence:[{name:"ASI loader",kind:"Alternative",origin:"README",line:"Requires ViceHook or VISE."}]};
 if(cmd==="github_preview"||cmd==="remap"){
   const key=args.loader==="plugins"?":plugins/Demo.asi":"Demo.asi";
   if(window.pair){
     const ini=key.replace(".asi",".ini");
     return {token:5,runner:"Test VODKA",shared:[],kept:[],receipt:{source:"https://github.com/example/pair · v1 · Demo.zip",files:[key,ini],bytes:12},
       manifest:{analysis:{loose_asi:key,loader:args.loader,plugin:args.loader==="plugins",reason:"ASI",installers:[]},root:"",prefix:"",omit:[],extras:[],items:{"Demo.asi":{kind:"Plugin",destination:key,selectable:true},"Demo.ini":{kind:"Settings",destination:ini,selectable:true}}}};
   }
   return {token:4,runner:"Test VODKA",shared:[],kept:[],receipt:{source:"https://github.com/example/asi · v1 · Demo.zip",files:[key],bytes:12},
     manifest:{analysis:{loose_asi:key,loader:args.loader,plugin:args.loader==="plugins",reason:"ASI",installers:[]},root:"",prefix:"",omit:[],extras:[],items:{"Demo.asi":{kind:"Plugin",destination:key,selectable:true}}}};
 }
 if(cmd==="inspect_local"&&window.setupOnly)return {token:9,runner:"Test VODKA",shared:[],kept:[],receipt:{source:"Bundle.zip",files:[],bytes:0},manifest:{analysis:{external_only:true,installers:["Bundle_Installer.exe"],reason:"Bundled installer runtime detected."},items:{"Bundle_Installer.exe":{},"_installer/core.dll":{}}}};
 if(cmd==="inspect_local"&&window.mixed)return {token:2,runner:"Test VODKA",shared:[],kept:[],update:{source:"Demo-1.zip",previous:{":scripts/Demo.luau":"hash"}},
   receipt:{source:"Demo-2.zip",files:[":scripts/Demo.luau",":plugins/Input.asi"],bytes:12},
   manifest:{analysis:{directories:["plugins","scripts"],documents:["README.md"],evidence:[{name:"VISE",kind:"Required",origin:"README.md",line:"Requires VISE."}],script:true,plugin:true,requires_vise:true,reason:"Mixed",installers:[]},prefix:"",root:"",items:{
     "Demo.luau":{kind:"Plugin",destination:":scripts/Demo.luau",selectable:true},
     "Input.asi":{kind:"Plugin",destination:":plugins/Input.asi",selectable:true}
   }}};
 if(cmd==="inspect_local")return {token:1,runner:"Test VODKA",shared:[],kept:[{path:":scripts/Demo.luau",current:"",defaults:""}],
   receipt:{source:"Demo.zip",files:[":scripts/Demo.luau"],bytes:12},
   manifest:{analysis:{script:true,plugin:false,requires_vise:true,reason:"Script layout",installers:[]},prefix:"",root:"",items:{
     "Demo.luau":{kind:"Plugin",destination:":scripts/Demo.luau",selectable:true},
     "README.md":{kind:"Documentation",destination:null,selectable:false}
   }}};
 const info=path=>({path,identity:path.toLowerCase(),name:path==="Test VODKA"?"VODKA":"Tequila",exe:path==="Test VODKA"?"vodka.exe":"tequila.exe",stamp:"123",mode:path==="Test VODKA"?"Managed":"Inventory only",folders:["mods"],signals:[]});
 if(cmd==="discover_runners")return [info("Test VODKA"),info("Test Tequila")];
 if(cmd==="inspect_runner")return info(args.path);
 if(cmd==="build_folder")return args.archive?"fork.zip":"packaged";
 if(cmd==="shared_library"){
   const row={name:"Demo Motel",group:"demo",id:"demo",source:"example",files:["mods/demo.dll"],version:"v1",status:"Installed",path:"Test VODKA"};
   if(args.action==="buildLink"){window.savedFork=args.arg;return null}
   if(args.action==="buildOpen"){window.openedFork=args.arg;return null}
   if(args.action==="buildList")return {folder:window.savedFork?"packages/demo/personal":null,active:"example",original:"example",options:["Personal demo"]};
   if(args.action==="buildPreview")return {from:"example",token:"abc",files:["Replace demo.dll"]};
   if(args.action==="buildApply"){window.buildTarget=args.arg.target;return null}
   if(args.action==="details")return {history:[],builds:[],profile:"Default"};
   if(args.action==="preview")return {...row,token:"proof"};
   if(args.action==="apply"){window.copied=args.arg;return null}
   return {rows:window.copied?[row,{...row,path:"Test Tequila",copy:true}]:[row],matches:[],errors:[]}
 }
 if(cmd==="runner_inventory")return [{path:"mods/tequila-demo.dll",kind:"DLL",size:12}];
 if(args?.runner==="Test Tequila"&&["inventory","framework_status","manage","install_native","inspect_local","drop_package"].includes(cmd)) window.badRunnerCall=cmd;
 if(cmd==="discover_vodka")return "Test VODKA";
 if(cmd==="choose_folder")return "Test Library";
 if(cmd==="runner_label")return "VODKA";
 if(cmd==="inventory")return [{path:"plugins/demo.asi",kind:"ASI",size:180,owner:"VISE",framework:true,verified:true}];
 if(cmd==="framework_status")return {verified:true,installed:"v1.1.0",total:3,missing:[],dependents:[]};
 if(cmd==="app_update_status")return {version:window.currentApp?null:"0.9.99",notes:"Test",trusted:true};
 if(cmd==="check_release")return {tag_name:"v2.0",body:"Publisher notes here",relation:"newer",assets:[{id:111,name:args.link.includes("letilav0")?"VISE-Runner-Bundle-2.0-windows-x64.zip":"Example.zip",digest:"sha256:"+"a".repeat(64)}],checkedAt:1234};
 if(cmd==="approve")return !!window.confirmUpdate;
 if(cmd==="manage"&&args.action==="quickUpdate")window.usedQuick=(window.usedQuick||0)+1;
 if(cmd==="manage"&&args.action==="stage")window.staged={source:"https://github.com/example/demo · v2.0 · Example.zip",files:{"motel.dll":"b"}};
 if(cmd==="manage"&&args.action==="cancel")window.staged=null;
 if(cmd==="collection_catalog")return window.catalog={repo:"example/pack",commit:"1".repeat(40),pack_version:"1.0",missing:[],requires:{},mods:["a","b"].map(id=>({id,name:"Option "+id,optional_synergies:[],hotkeys:[],summary:"Optional",category:"Sample",version:"1.0",files:[{install_rel:"bin/scripts/"+id+".luau",pack_rel:"pack/bin/scripts/"+id+".luau",sha256:"f".repeat(64)}]}))};
 if(cmd==="install_collection"){
   window.selection=args;
   return;
 }
 if(cmd==="manage"&&window.selection){
   const origin={repo:"example/pack",component:window.catalog.mods[0],commit:window.catalog.commit,total:2,pack_version:"1.0"};
   return {mods:{"collection:example/pack/a":{name:"Option a",files:{":scripts/a.luau":"f"},parked:[],history:[],builds:[],source:"Collection · 1.0",manifest:{collection:origin,items:{}}}},activity:[],issues:{},interrupted:[],profiles:{},profile:"Default"};
 }
 if(cmd==="manage")return {mods:{demo:{next:window.staged,name:"Demo Motel",files:{"motel.dll":"a"},parked:[],history:[],builds:[],source:"https://github.com/example/demo · v1.0",previous_settings:{}}},activity:[],issues:{},interrupted:[],profiles:{},profile:"Default"};
 return [];
 }};
});
p.setDefaultTimeout(3500);
const click=name=>p.getByRole('button',{name,exact:true}).first().click();
const nav=name=>p.locator('nav').getByRole('button',{name,exact:true}).click();
const width=async name=>{const bad=await p.locator('main').evaluate(m=>m.scrollWidth-m.clientWidth);if(bad>1)errors.push(name+' overflow '+bad)};
await p.goto('http://modvi.test/');
await click('Use detected VODKA');
await click('Choose folder');
await click('Open library');
await p.getByText('Demo Motel',{exact:true}).first().waitFor();
await p.reload();
await p.getByText('Demo Motel',{exact:true}).first().waitFor();
await p.keyboard.press("Control+f");
assert(await p.getByRole("searchbox").evaluate(e=>e===document.activeElement));
await click("Open Demo Motel");
await p.locator(".modTabs").waitFor();
await p.keyboard.press("Escape");
await p.locator(".miniName").waitFor();
await p.waitForTimeout(150);
assert(await p.locator(".openMod").first().evaluate(e=>e===document.activeElement),"Back focus");
await click("Toggle sidebar");
assert(await p.locator('.miniName strong').first().isVisible(),"Compact sidebar hid mod name");
await click("Toggle sidebar");
await p.locator('.bell').click();
await click("Mark all read");
assert.equal(await p.locator('.bell b').count(),0);
await p.reload();
await p.locator(".miniName").waitFor();
assert.equal(await p.locator('.bell b').count(),0);
await nav("Help");
await p.getByRole("searchbox").fill('backup');
assert(await p.locator('.guide details[open]').count()>0);
for(const w of [1220,800]){
 await p.setViewportSize({width:w,height:w===800?560:800});
 for(const tab of ['Settings','Library','Changes','Updates','Profiles','Inventory','Frameworks','Help']){
 await nav(tab);await p.waitForTimeout(90);await width(tab+w);

 if(tab==='Settings')for(const s of ['Appearance','Runners','Storage','Updates','Backup and recovery','About']){
 await p.locator('.settingLinks').getByRole('button',{name:s,exact:true}).click();await width(s+w);
 }
 }
}
await nav("Settings");
await p.locator(".settingLinks").getByText("Updates").click();
await p.getByLabel("Check mods, publisher releases and VISE automatically").uncheck();
await nav("Updates");
await p.getByText(/Automatic checks off/).waitFor();
await click("Check mods and VISE");
await p.getByText("Demo Motel",{exact:true}).first().waitFor();
await p.locator(".appUpdates").waitFor();
await nav("ModVI updates");
await p.evaluate(()=>window.currentApp=true);
await p.locator(".appUpdateDialog").getByRole("button",{name:"Check now"}).click();
await p.locator(".appUpdateDialog").getByText("Up to date",{exact:true}).waitFor();
await click("Close updates");
assert.equal(await p.locator("main .appUpdates").count(),0);
await nav("ModVI updates");
await p.getByText("Application updates",{exact:true}).waitFor();
await click("Close updates");
await p.getByText("Release notes · VISE v2.0",{exact:true}).click();
await p.getByText("Publisher notes here",{exact:true}).waitFor();
await click("Update now");
assert(!await p.evaluate(()=>window.usedQuick));
await p.evaluate(()=>window.confirmUpdate=true);
await click("Update now");
await p.getByText("Demo Motel updated to v2.0.",{exact:true}).waitFor();
assert.equal(await p.evaluate(()=>window.usedQuick),1);
assert.equal(await p.locator(".modTabs").count(),0);
await click("Review first");
await p.getByRole("button",{name:"Apply update",exact:true}).waitFor();
assert.equal(await p.evaluate(()=>window.usedQuick),1);
assert.equal(await p.getByText("Download queue",{exact:true}).count(),0);
await click("Discard");
await nav("Inventory");
await click("View Frameworks");
await p.getByRole("heading",{name:"Frameworks",exact:true}).waitFor();
await click("+ Add mod");
await click("Choose archive or mod file");
const tracking=p.getByRole("button",{name:"Track existing script",exact:true});
await tracking.waitFor();
assert(await tracking.isDisabled());
await p.getByText("Documentation · Library only",{exact:true}).waitFor();
await p.getByText("scripts/Demo.luau",{exact:true}).waitFor();
await p.getByLabel(/I trust this package/).check();
assert(await tracking.isEnabled());
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await click("+ Add mod");
await p.evaluate(()=>{window.mixed=true;window.sendDrop({payload:{paths:["Demo-2.zip"],position:{x:10,y:10}}})});
const update=p.getByRole("button",{name:"Update local package",exact:true});
await update.waitFor();
assert(await update.isDisabled());
assert.equal(await p.evaluate(()=>window.dropCount),1);
await p.getByText("Evidence · README.md").waitFor();
await p.getByText("Runner · Plugin missing").waitFor();
await p.getByText("Plugin · plugins/Input.asi",{exact:true}).waitFor();
await p.getByLabel(/I trust this package/).check();
assert(await update.isEnabled());
await click("Manage VISE →");
await click("← Back to import");
assert(await update.isEnabled());
assert(await p.locator(".importGrid").evaluate(el=>el.scrollWidth<=el.clientWidth+1));
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await p.evaluate(()=>{
 const clipboardData=new DataTransfer();
 clipboardData.setData("text/plain","https://github.com/example/asi/releases/tag/v1");
 window.dispatchEvent(new ClipboardEvent("paste",{clipboardData,cancelable:true}));
});
await p.getByText("ASI loader · Choose one").waitFor();
for(const width of [800,1220]){
 await p.setViewportSize({width,height:720});
 assert(await p.locator("dialog").evaluate(el=>el.scrollWidth<=el.clientWidth+1));
}
const recommended=p.locator(".loaderOptions button").filter({hasText:"Recommended"});
assert((await recommended.innerText()).includes("VISE"));
const approveAsi=p.getByRole("button",{name:"Install files",exact:true});
await p.getByLabel(/I trust this package/).check();
assert(await approveAsi.isDisabled());
await recommended.click();
await p.getByText("Plugin · plugins/Demo.asi",{exact:true}).waitFor();
assert(await approveAsi.isDisabled());
await p.getByLabel(/I trust this package/).check();
assert(await approveAsi.isEnabled());
await p.locator(".loaderOptions button").filter({hasText:"ViceHook"}).click();
await p.getByText("Plugin · mods/Demo.asi",{exact:true}).waitFor();
assert(await approveAsi.isDisabled());
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await p.evaluate(()=>{
 window.pair=true;
 const clipboardData=new DataTransfer();
 clipboardData.setData("text/plain","https://github.com/example/pair/releases/tag/v1");
 window.dispatchEvent(new ClipboardEvent("paste",{clipboardData,cancelable:true}));
});
await p.getByText("Settings · plugins/Demo.ini",{exact:true}).waitFor();
await p.getByText("Plugin · plugins/Demo.asi",{exact:true}).waitFor();
await p.getByText(/Below recommendation/).waitFor();
await p.getByLabel(/I trust this package/).check();
await p.locator(".loaderOptions button").filter({hasText:"ViceHook"}).click();
await p.getByText("Settings · mods/Demo.ini",{exact:true}).waitFor();
await p.getByText("Plugin · mods/Demo.asi",{exact:true}).waitFor();
await p.getByText(/Override active/).waitFor();
assert(await approveAsi.isDisabled());
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await p.evaluate(()=>window.setupOnly=true);
await click("+ Add mod");
await click("Choose archive or mod file");
await p.getByText("2 package files · No direct deployment to the runner").waitFor();
const setup=p.getByRole("button",{name:"Run setup…",exact:true});
await setup.waitFor();
assert(await setup.isDisabled());
assert.equal(await p.getByRole("button",{name:"Install files",exact:true}).count(),0);
await p.getByLabel(/I trust this package/).check();
assert(await setup.isEnabled());
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await click("+ Add mod");
await click("Import from GitHub");
await p.getByLabel("GitHub repository or release URL").fill("https://github.com/example/pack");
await click("Find collection or release");
await p.getByText("Option b").waitFor();
assert.equal(await p.locator(".collection input:checked").count(),0);
await p.locator(".collection article").first().getByRole("checkbox").check();
await click("Review selection");
assert.equal(await p.locator(".collection article").count(),1);
assert(await p.getByRole("button",{name:"Download, verify and install"}).isDisabled());
await p.getByLabel(/I trust these files/).check();
await click("Download, verify and install");
await p.locator("dialog").waitFor({state:"detached"});
const selected=await p.evaluate(()=>window.selection);
assert.deepEqual(selected.ids,["a"]);
assert.equal(selected.revision,"1".repeat(40));
await click("Browse collection");
await p.getByText("Installed",{exact:true}).first().waitFor();
assert(await p.locator(".collection article").first().getByRole("checkbox").isDisabled());
assert.equal(await p.locator(".collection input:checked").count(),0);
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await click("Group by collection");
assert.equal(await p.locator(".collectionHead").count(),0);
await click("Switch runner");
await click("Add runner");
await click("Tequila only");
await p.getByText(/No ModVI packages installed on Tequila/).waitFor();
await click("VODKA only");
await p.locator(".sharedTitle").waitFor();
await click("All runners");
await p.locator(".sharedTitle").click();
await click("Files");
await p.getByText("mods/demo.dll",{exact:true}).waitFor();
await click("Runners");
await click("Install on Tequila");
const confirm=p.getByRole("button",{name:"Confirm installation"});
assert(await confirm.isDisabled());
await p.getByLabel(/I trust this package/).check();
await confirm.click();
await p.getByText(/installed. Verify loading/).waitFor();
await click("Back to Library");
await p.getByText("Tequila · v1 · Installed").waitFor();
assert.equal(await p.evaluate(()=>window.copied.target),"Test Tequila");
await nav("Inventory");
await p.getByText("tequila-demo.dll",{exact:true}).first().waitFor();
await click("+ Add mod");
await p.getByText(/Installing to Tequila/).waitFor();
await click("Check Tequila VISE");
await p.getByText(/Checked .*ViceHook DLL/).waitFor();
await click("← Back to import");
await click("Choose archive or mod file");
await p.getByText("Plugin · mods/Garage.dll").waitFor();
const installNative=p.getByRole("button",{name:"Install files",exact:true});
assert(await installNative.isDisabled());
await p.getByLabel(/I trust this package/).check();
assert(await installNative.isEnabled());
await p.locator("dialog").getByRole("button",{name:"Close",exact:true}).click();
await nav("Frameworks");
await click("Install VISE");
await p.getByText("Canceled.",{exact:true}).waitFor();
assert.equal(await p.evaluate(()=>window.setupTarget),"Test Tequila");
assert.equal(await p.getByRole("button",{name:"Install VISE"}).count(),1);
await p.evaluate(()=>window.core=true);
await click("Recheck");
await p.getByText("Core detected").waitFor();
await nav("Library");
await click("Tequila only");
await p.getByText("Tequila · v1 · Installed").waitFor();
assert.equal(await p.getByText("VODKA · v1 · Installed").count(),0);
await p.locator(".sharedTitle").click();
for(const section of ["Overview","Dependencies","Release notes","Files","Settings","Versions","Personal builds","Licenses","Runners"])await p.locator(".modTabs").getByRole("button",{name:section,exact:true}).click();
await p.getByRole("button",{name:"Remove copy"}).waitFor();
await click("Personal builds");
await click("Import folder");await p.getByText("packaged",{exact:true}).waitFor();await click("Cancel");
await p.evaluate(()=>window.dispatchEvent(new CustomEvent("modvi-build-drop",{detail:["dropped.zip"]})));
await p.getByText("dropped.zip").waitFor();await click("Cancel");
await click("Import ZIP");
await p.getByLabel("Build name").fill("My patch");await p.getByPlaceholder("1.0-local.1").fill("1.1");await click("Save to library");
await click("Open builds folder");
assert.deepEqual(await p.evaluate(()=>window.savedFork),{path:"fork.zip",name:"My patch",version:"1.1",remember:false,target:"Test Tequila",id:"demo"});
assert.equal(await p.evaluate(()=>window.openedFork.target),"Test Tequila");
assert.equal(await p.evaluate(()=>window.buildTarget),undefined);
await click("Review switch");await click("Apply switch");await p.getByText("Build switched on this runner.").waitFor();assert.equal(await p.evaluate(()=>window.buildTarget),"Test Tequila");
await p.keyboard.press("Escape");
await p.locator(".sharedTitle").waitFor();
assert.equal(await p.evaluate(()=>window.badRunnerCall),undefined);
await p.reload();
await p.locator(".sharedTitle").waitFor();
assert.equal(await p.evaluate(()=>window.badRunnerCall),undefined);
await click("Switch runner");
await click("Switch");
await p.getByText("Demo Motel",{exact:true}).first().waitFor();
await p.locator(".miniName").first().waitFor();
await click("Tequila only");
await p.getByText(/No ModVI packages installed on Tequila/).waitFor();
await click("All runners");
await p.locator(".sharedTitle").click();
await p.locator(".modTabs").waitFor();
await click("Runners");
await p.getByRole("button",{name:"Install on Tequila"}).waitFor();
await click("Back to Library");
await p.locator(".sharedTitle").waitFor();
assert.deepEqual(errors,[]);console.log('UI smoke passed');
} catch(e){console.log(e.message);process.exitCode=1}finally{await browser.close()}
})()
