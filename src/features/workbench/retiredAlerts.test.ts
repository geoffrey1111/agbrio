import {expect,it,vi} from 'vitest';
import {retireRuntimeAlerts} from './retiredAlerts';
const store=()=>{const values=new Map<string,string>();return {getItem:(k:string)=>values.get(k)??null,setItem:(k:string,v:string)=>{values.set(k,v);}};};
const target={threadId:'a',generation:1,cwd:'D:/x'};
it('clears saved alert receivers once and leaves the rest of the record alone',async()=>{
 const call=vi.fn(async(command:string)=>command==='local_safety_status'?{settings:{recoveryEnabled:true,alertTarget:target,fallbackTargets:[target]}}:{}) as never,s=store();
 await retireRuntimeAlerts(call,s);await retireRuntimeAlerts(call,s);
 expect(call).toHaveBeenCalledTimes(2);expect(call).toHaveBeenLastCalledWith('local_safety_save',{settings:{recoveryEnabled:true,alertTarget:null,fallbackTargets:[]}});
});
it('writes nothing when no conversation receives alerts, and tries again after a failed read',async()=>{
 const s=store(),failed=vi.fn().mockRejectedValue(Error('offline'));await retireRuntimeAlerts(failed as never,s);
 const call=vi.fn(async()=>({settings:{recoveryEnabled:false,alertTarget:null}}));await retireRuntimeAlerts(call as never,s);
 expect(call).toHaveBeenCalledTimes(1);expect(call).toHaveBeenCalledWith('local_safety_status');
});
