import {readFile} from 'node:fs/promises';
import vm from 'node:vm';
import {test} from 'node:test';
import assert from 'node:assert/strict';

const code=await readFile(new URL('./worker.js',import.meta.url),'utf8');
const origin='https://router.example',scope=`${origin}/agbrio-native-probe-1204/`;
function probe({rejectNative=false,failLogging=false}={}){
 const handlers=new Map(),opened=[],records=new Map();
 const self={location:{origin,href:`${scope}worker.js`},registration:{scope},
  addEventListener:(name,handler)=>handlers.set(name,handler),
  clients:{async openWindow(url){opened.push(url);if(rejectNative&&url.startsWith('agbrio:'))throw Object.assign(Error('scheme refused'),{name:'TypeError'});return null;}}};
 const cache={async match(key){return records.get(key)?.clone();},async put(key,value){if(failLogging)throw Error('storage full');records.set(key,value);}};
 vm.runInNewContext(code,{self,URL,Response,caches:{async open(){return cache;}}});
 return {handlers,opened,async click(data){let work;handlers.get('notificationclick')({notification:{data,close(){}},waitUntil(promise){work=promise;}});await work;},
  async logs(){return [...records.values()].length?await [...records.values()][0].clone().json():[];}};
}
const target={mode:'direct',native:'agbrio://sessions/test/messages/item',relay:`${scope}index.html?relay=1`,fallback:'/mobile/notifications?event=123'};
test('direct click attempts the exact native navigation without treating null as delivery',async()=>{
 const p=probe();await p.click(target);assert.deepEqual(p.opened,[target.native]);
 assert.equal((await p.logs()).find(row=>row.kind==='openWindow').result,'null-unknown');
 assert.equal(p.handlers.has('push'),false);assert.equal(p.handlers.has('fetch'),false);
});
test('rejected custom scheme retains the exact PWA notification fallback',async()=>{
 const p=probe({rejectNative:true});await p.click(target);
 assert.deepEqual(p.opened,[target.native,`${origin}${target.fallback}`]);
 assert.equal((await p.logs()).find(row=>row.kind==='openWindow-rejected').result,'TypeError');
});
test('relay mode opens only the isolated same-origin page',async()=>{
 const p=probe();await p.click({...target,mode:'relay'});assert.deepEqual(p.opened,[target.relay]);
});
test('a logging failure never undoes successful navigation by opening the fallback too',async()=>{
 const p=probe({failLogging:true});await assert.rejects(p.click(target));
 assert.deepEqual(p.opened,[target.native]);
});
test('foreign origins, root scopes, commands and credential-bearing targets cannot open a window',async()=>{
 for(const delta of [{relay:'https://other.example/relay'},{relay:`${origin}/mobile`},
  {fallback:'https://other.example/mobile'},{fallback:'/v1/mobile/auth/session'},
  {native:'agbrio://commands/send'},{native:'agbrio://owner@sessions/test'},
  {native:'agbrio://sessions/test?command=SEND'}]){
  const p=probe();await p.click({...target,...delta});assert.deepEqual(p.opened,[],JSON.stringify(delta));
 }
});
