import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {afterEach,expect,it,vi} from 'vitest';
import {readNativeNavigation,saveNativeNavigation,NATIVE_PREFERENCE_CACHE,NATIVE_PREFERENCE_KEY} from './NativeNotificationSettings';
const source=readFileSync(resolve('public/service-worker.js'),'utf8');
const relay=readFileSync(resolve('public/native-notification.js'),'utf8');
afterEach(()=>vi.unstubAllGlobals());
function storage(){const spaces=new Map<string,Map<string,Response>>();vi.stubGlobal('caches',{open:async(name:string)=>{const values=spaces.get(name)??new Map();spaces.set(name,values);return{match:async(key:string)=>values.get(key)?.clone(),put:async(key:string,value:Response)=>values.set(key,value.clone())};}});return spaces;}
it('keeps native navigation off until this installation explicitly enables it',async()=>{storage();expect(await readNativeNavigation()).toBe(false);});
it('opt-in primes only the two identified public assets and stores one boolean',async()=>{
 const spaces=storage();const fetch=vi.fn(async(path:string)=>new Response(path.endsWith('.html')?'<meta name="agbrio-native-relay" content="1">':'/* agbrio-native-relay-v1 */'));vi.stubGlobal('fetch',fetch);
 await saveNativeNavigation(true);expect(await readNativeNavigation()).toBe(true);expect(fetch).toHaveBeenCalledTimes(2);
 expect(await spaces.get(NATIVE_PREFERENCE_CACHE)!.get(NATIVE_PREFERENCE_KEY)!.clone().json()).toEqual({enabled:true});
 await saveNativeNavigation(false);expect(await readNativeNavigation()).toBe(false);expect(fetch).toHaveBeenCalledTimes(2);
});
it('never enables native mode or caches a login page returned as status 200',async()=>{
 const spaces=storage();vi.stubGlobal('fetch',vi.fn(async()=>new Response('<html>sign in</html>')));
 await expect(saveNativeNavigation(true)).rejects.toThrow('NATIVE_RELAY_IDENTITY');expect(await readNativeNavigation()).toBe(false);
 expect(spaces.get('agbrio-native-navigation-v1')!.size).toBe(0);
});
async function click(data:unknown,enabled:boolean,existing=true){
 storage();if(enabled)await (await caches.open(NATIVE_PREFERENCE_CACHE)).put(NATIVE_PREFERENCE_KEY,new Response('{"enabled":true}'));
 const handlers=new Map<string,(event:any)=>void>(),navigate=vi.fn(async()=>({focus:vi.fn()})),openWindow=vi.fn();
 vi.stubGlobal('self',{location:{origin:'https://router.example'},addEventListener:(n:string,h:any)=>handlers.set(n,h)});
 vi.stubGlobal('clients',{matchAll:async()=>existing?[{url:'https://router.example/mobile',navigate}]:[],openWindow});
 new Function(source)();let work!:Promise<unknown>;
 handlers.get('notificationclick')!({notification:{data,close(){}},waitUntil:(p:Promise<unknown>)=>work=p});await work;return{navigate,openWindow};
}
it('uses the verified HTTPS relay only for an exact opted-in watch notification',async()=>{
 const {navigate}=await click({target:'/mobile/notifications?event=42',sequence:42},true);
 expect(navigate).toHaveBeenCalledWith('https://router.example/mobile/native-open.html?event=42');
});
it('opens the same exact relay when the PWA has no window client',async()=>{
 const {openWindow}=await click({target:'/mobile/notifications?event=42',sequence:42},true,false);
 expect(openWindow).toHaveBeenCalledWith('https://router.example/mobile/native-open.html?event=42');
});
it('keeps ordinary, Bridge, foreign-origin and mismatched notification behavior',async()=>{
 for(const [data,enabled,expected] of [
  [{target:'/mobile/notifications?event=42',sequence:42},false,'/mobile/notifications?event=42'],
  [{target:'/mobile?workstream=b&reply=r'},true,'/mobile?workstream=b&reply=r'],
  [{target:'/mobile/notifications?event=42',sequence:43},true,'/mobile/notifications?event=42'],
  [{target:'https://other.example/mobile/notifications?event=42',sequence:42},true,'/mobile']
 ] as const){const {navigate}=await click(data,enabled);expect(navigate).toHaveBeenCalledWith(`https://router.example${expected}`);}
});
it('relay URLs navigate only to an original notification and reject command or origin injection',()=>{
 for(const search of ['?event=42','?event=0','?event=42&command=SEND','?event=42&origin=https://other.example','?event=abc']){
  const location={search,href:'unchanged'},nodes=Object.fromEntries(['native','fallback','status'].map(id=>[id,{href:'',hidden:true,textContent:''}]));
  new Function('location','document',relay)(location,{getElementById:(id:string)=>nodes[id]});
  if(search==='?event=42'){expect(location.href).toBe('agbrio://notifications/42');expect(nodes.fallback.href).toBe('/mobile/notifications?event=42');}
  else{expect(location.href).toBe('unchanged');expect(nodes.native.hidden).toBe(true);}
 }
});
