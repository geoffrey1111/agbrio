import {useEffect,useState} from 'react';
import {t as uiText} from '../i18n';

export const NATIVE_PREFERENCE_CACHE='agbrio-client-preferences-v1';
export const NATIVE_PREFERENCE_KEY='/agbrio-native-navigation-preference';
const ASSET_CACHE='agbrio-native-navigation-v1';
export async function readNativeNavigation():Promise<boolean>{
 const cache=await caches.open(NATIVE_PREFERENCE_CACHE),value=await cache.match(NATIVE_PREFERENCE_KEY);
 return value? (await value.json()).enabled===true:false;
}
export async function saveNativeNavigation(enabled:boolean){
 // Only cache these two tiny public assets, on explicit opt-in. Never request
 // push permission, subscribe, authenticate, send a task or access private data.
 if(enabled){
  const cache=await caches.open(ASSET_CACHE),abort=new AbortController();
  const timer=setTimeout(()=>abort.abort(),10000);
  try{await Promise.all([
   ['/mobile/native-open.html','name="agbrio-native-relay" content="1"'],
   ['/native-notification.js','/* agbrio-native-relay-v1 */']
  ].map(async([path,marker])=>{
   const response=await fetch(path,{credentials:'same-origin',cache:'no-store',signal:abort.signal});
   if(!response.ok||response.redirected)throw Error('NATIVE_RELAY_UNAVAILABLE');
   const body=await response.clone().text();
   if(body.length>32000||!body.includes(marker))throw Error('NATIVE_RELAY_IDENTITY');
   await cache.put(path,response);
  }));}finally{clearTimeout(timer);}
 }
 const cache=await caches.open(NATIVE_PREFERENCE_CACHE);
 await cache.put(NATIVE_PREFERENCE_KEY,new Response(JSON.stringify({enabled}),{headers:{'content-type':'application/json'}}));
}
export function NativeNotificationSettings(){
 const [enabled,setEnabled]=useState<boolean|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState('');
 const eligible=/iPhone|iPad|iPod/.test(navigator.userAgent)||(navigator.platform==='MacIntel'&&navigator.maxTouchPoints>1);
 const standalone=(navigator as Navigator&{standalone?:boolean}).standalone===true;
 useEffect(()=>{let alive=true;if(eligible&&standalone)void readNativeNavigation().then(value=>{if(alive)setEnabled(value);},()=>{if(alive)setError(uiText('暂时无法读取通知打开方式。'));});return()=>{alive=false;};},[eligible,standalone]);
 if(!eligible||!standalone)return null;
 async function change(next:boolean){if(busy)return;setBusy(true);setError('');try{await saveNativeNavigation(next);setEnabled(next);}catch{setError(uiText('未能保存，请确认电脑在线后重试。'));}finally{setBusy(false);}}
 return <section className="v3-mobile-push-card" style={{gridTemplateColumns:'minmax(0, 1fr)'}} aria-label={uiText('原生客户端')}>
  <h3>{uiText('原生客户端')}</h3>
  <label><input type="checkbox" checked={enabled===true} disabled={busy||enabled===null} onChange={event=>void change(event.target.checked)}/>{uiText('通知优先打开原生 App')}</label>
  <p>{uiText('仅影响这台手机。对话通知可跳转原生客户端；Bridge 通知仍在 PWA 打开。')}</p>
  <p>{uiText('原生 App 不可用时，可在中转页继续使用 PWA。请保留此主屏幕应用接收通知。')}</p>
  {error&&<p role="alert">{error}</p>}
 </section>;
}
