import {invoke} from '@tauri-apps/api/core';
/** Memory and disk alerts were removed (2026-12-24). An older setup may still name conversations that
 * receive them, so the desktop clears those receivers once. Everything else in the record stays as it was. */
type Target={threadId:string;generation:number;cwd:string};
type Status={settings:{recoveryEnabled:boolean;alertTarget:Target|null;fallbackTargets?:Target[]}};
const DONE='agbrio.runtime-alerts-retired.v1';
export async function retireRuntimeAlerts(call:<T>(command:string,args?:Record<string,unknown>)=>Promise<T>=invoke,storage:Pick<Storage,'getItem'|'setItem'>=window.localStorage){
 try{
  if(storage.getItem(DONE))return;
  const {settings}=await call<Status>('local_safety_status');
  if(settings.alertTarget||settings.fallbackTargets?.length)await call('local_safety_save',{settings:{...settings,alertTarget:null,fallbackTargets:[]}});
  storage.setItem(DONE,'1');
 }catch{/* Nothing was marked done, so the next start tries again. */}
}
