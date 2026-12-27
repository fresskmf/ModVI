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
 window.__TAURI_INTERNALS__={transformCallback:()=>1,unregisterCallback:()=>{},metadata:{currentWindow:{label:"main"},currentWebview:{label:"main"}},invoke:async(cmd,args)=>{
 if(cmd.startsWith("plugin:"))return 1;
 if(cmd==="discover_vodka")return "Test VODKA";
 if(cmd==="choose_folder")return "Test Library";
 if(cmd==="runner_label")return "VODKA";
 if(cmd==="inventory")return [{path:"plugins/demo.asi",kind:"ASI",size:180,owner:"VISE",framework:true,verified:true}];
 if(cmd==="framework_status")return {verified:true,installed:"v1.1.0",total:3,missing:[],dependents:[]};
 if(cmd==="app_update_status")return {version:"0.9.99",notes:"Test",trusted:true};
 if(cmd==="check_release")return {tag_name:"v2.0",relation:"newer",assets:[],checkedAt:1234};
 if(cmd==="manage")return {mods:{demo:{name:"Demo Motel",files:{"motel.dll":"a"},parked:[],history:[],builds:[],source:"https://github.com/example/demo · v1.0",previous_settings:{}}},activity:[],issues:{},interrupted:[],profiles:{},profile:"Default"};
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
await nav("Inventory");
await click("View Frameworks");
await p.getByRole("heading",{name:"Frameworks",exact:true}).waitFor();
assert.deepEqual(errors,[]);console.log('UI smoke passed');
} catch(e){console.log(e.message);process.exitCode=1}finally{await browser.close()}
})()
