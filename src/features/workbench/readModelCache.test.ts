import {afterEach,expect,it,vi} from "vitest";
import {ReadModelCache} from "./readModelCache";
const caches:ReadModelCache[]=[];
it("manual refresh can retire a stuck read without a late result replacing the new page",async()=>{
 const c=cache();let finish!:(v:string)=>void;const old=c.read("board:character",()=>new Promise<string>(r=>finish=r));await Promise.resolve();
 expect(await c.refresh("board:character",async()=>"fresh",2000,{supersede:true})).toBe("fresh");
 finish("old");expect(await old).toBe("fresh");expect(c.peek("board:character")).toBe("fresh");
});
function cache(){const c=new ReadModelCache(()=>localStorage);caches.push(c);return c;}
afterEach(()=>{for(const c of caches.splice(0))c.dispose();localStorage.clear();vi.useRealTimers();vi.restoreAllMocks();});
it("deduplicates cold reads and returns a warm snapshot without another request",async()=>{
 const c=cache();let done!:(v:string)=>void;const load=vi.fn(()=>new Promise<string>(r=>done=r));
 const a=c.read("bridge:a",load),b=c.read("bridge:a",load);await Promise.resolve();expect(load).toHaveBeenCalledTimes(1);done("full body");expect(await a).toBe("full body");expect(await b).toBe("full body");expect(await c.read("bridge:a",load)).toBe("full body");expect(load).toHaveBeenCalledTimes(1);
});
it("updates a mounted reader quietly on its schedule and survives a failed refresh",async()=>{
 vi.useFakeTimers();const c=cache(),changed=vi.fn();c.subscribe("chat:a",changed);const load=vi.fn().mockResolvedValueOnce("old").mockResolvedValueOnce("new").mockRejectedValue(new Error("offline"));
 await c.read("chat:a",load,5000);await vi.advanceTimersByTimeAsync(5000);expect(c.peek("chat:a")).toBe("new");expect(changed).toHaveBeenCalledTimes(2);await vi.advanceTimersByTimeAsync(5000);expect(c.peek("chat:a")).toBe("new");expect(await c.read("chat:a",load)).toBe("new");expect(load).toHaveBeenCalledTimes(3);
});
it("warms unopened resources two at a time and pauses while hidden",async()=>{
 vi.useFakeTimers();const c=cache();const load=vi.fn().mockResolvedValue("ready");Object.defineProperty(document,"visibilityState",{configurable:true,value:"hidden"});for(let n=0;n<5;n++)c.warm(`bridge:${n}`,load);
 await vi.advanceTimersByTimeAsync(2000);expect(load).not.toHaveBeenCalled();Object.defineProperty(document,"visibilityState",{configurable:true,value:"visible"});document.dispatchEvent(new Event("visibilitychange"));await vi.advanceTimersByTimeAsync(0);expect(load).toHaveBeenCalledTimes(2);await vi.advanceTimersByTimeAsync(1000);expect(load).toHaveBeenCalledTimes(4);
});
it("restores bounded private snapshots only for the same live session scope",async()=>{
 vi.useFakeTimers();const first=cache();first.setScope("device:a");first.put("bridge:a",{text:"private body"});await vi.advanceTimersByTimeAsync(250);first.dispose();const reopened=cache();reopened.setScope("device:a");expect(reopened.peek("bridge:a")).toEqual({text:"private body"});reopened.setScope("device:b");expect(reopened.peek("bridge:a")).toBeUndefined();expect(localStorage.getItem("agbrio.private-read-cache.v1")).toBeNull();
});
it("logout fences an outstanding old-session read and removes persistent content",async()=>{
 const c=cache();c.setScope("device:a");let done!:(v:string)=>void;const request=c.read("chat:a",()=>new Promise<string>(r=>done=r));await Promise.resolve();c.clear();c.setScope("device:b");done("private old result");await expect(request).rejects.toThrow("READ_CACHE_SUPERSEDED");expect(c.peek("chat:a")).toBeUndefined();
});
it("binding mutation invalidates an old pending read instead of restoring old data",async()=>{
 const c=cache();let done!:(v:string)=>void;const request=c.read("bridge:a",()=>new Promise<string>(r=>done=r));await Promise.resolve();c.invalidate("bridge:a",true);done("old endpoint");await expect(request).rejects.toThrow("READ_CACHE_SUPERSEDED");expect(c.peek("bridge:a")).toBeUndefined();await c.refresh("bridge:a",async()=>"new endpoint");expect(c.peek("bridge:a")).toBe("new endpoint");
});
it("expired, corrupt and quota-limited storage do not block fresh reads",async()=>{
 vi.useFakeTimers();localStorage.setItem("agbrio.private-read-cache.v1",JSON.stringify({scope:"a",rows:[{key:"bridge:a",at:Date.now()-7*86400000-1,value:"expired"}]}));const c=cache();c.setScope("a");expect(c.peek("bridge:a")).toBeUndefined();vi.spyOn(Storage.prototype,"setItem").mockImplementation(()=>{throw Error("quota");});expect(await c.read("bridge:a",async()=>"fresh")).toBe("fresh");await vi.advanceTimersByTimeAsync(250);expect(c.peek("bridge:a")).toBe("fresh");
});
it("does not persist unscoped or oversized bodies",async()=>{
 vi.useFakeTimers();const c=cache();c.put("chat:a","unscoped");await vi.advanceTimersByTimeAsync(250);expect(localStorage.length).toBe(0);c.setScope("a");c.put("chat:b","x".repeat(1600000));c.put("bridge:a","small");await vi.advanceTimersByTimeAsync(250);const stored=localStorage.getItem("agbrio.private-read-cache.v1")!;expect(stored.length).toBeLessThan(1500000);expect(stored).toContain("small");expect(stored).not.toContain("chat:b");
});
it("a visible online wake retries a failed refresh immediately, without waiting for backoff",async()=>{
 vi.useFakeTimers();const c=cache();c.subscribe("bridge:a",()=>{});const load=vi.fn().mockResolvedValueOnce("old").mockRejectedValueOnce(Error("offline")).mockResolvedValue("current");await c.read("bridge:a",load,2000);await vi.advanceTimersByTimeAsync(2000);expect(c.peek("bridge:a")).toBe("old");window.dispatchEvent(new Event("online"));await vi.advanceTimersByTimeAsync(0);expect(c.peek("bridge:a")).toBe("current");expect(load).toHaveBeenCalledTimes(3);
});
it("entering a warm resource upgrades its slower background cadence",async()=>{
 vi.useFakeTimers();const c=cache(),load=vi.fn().mockResolvedValue("body");c.warm("bridge:a",load,30000);await vi.advanceTimersByTimeAsync(1000);expect(load).toHaveBeenCalledTimes(1);c.subscribe("bridge:a",()=>{});await c.read("bridge:a",load,2000);await vi.advanceTimersByTimeAsync(2000);expect(load).toHaveBeenCalledTimes(2);
});
it("navigation reads never refresh an expired warm snapshot, even after invalidation",async()=>{
 vi.useFakeTimers();const c=cache(),load=vi.fn().mockResolvedValue("body");await c.read("bridge:a",load,5000);const at=c.observedAt("bridge:a");
 vi.setSystemTime(Date.now()+16000);for(let n=0;n<8;n++)expect(await c.read("bridge:a",load,5000)).toBe("body");c.invalidate("bridge:a");expect(await c.read("bridge:a",load,5000)).toBe("body");expect(load).toHaveBeenCalledTimes(1);expect(c.observedAt("bridge:a")).toBe(at);
 await vi.advanceTimersByTimeAsync(1000);expect(load).toHaveBeenCalledTimes(2);
});
it("a resource keeps the same synchronization period after its last page listener leaves",async()=>{
 vi.useFakeTimers();const c=cache(),load=vi.fn().mockResolvedValue("body"),stop=c.subscribe("bridge:a",()=>{});await c.read("bridge:a",load,5000);stop();await vi.advanceTimersByTimeAsync(10000);expect(load).toHaveBeenCalledTimes(3);
});

it("desktop keeps its read clock hidden and does not queue every entry again on focus",async()=>{
 vi.useFakeTimers();const c=new ReadModelCache(()=>undefined,true);caches.push(c);const load=vi.fn().mockResolvedValue("body");await c.read("bridge:a",load,5000);Object.defineProperty(document,"visibilityState",{configurable:true,value:"hidden"});await vi.advanceTimersByTimeAsync(15000);expect(load).toHaveBeenCalledTimes(4);Object.defineProperty(document,"visibilityState",{configurable:true,value:"visible"});window.dispatchEvent(new Event("focus"));await vi.advanceTimersByTimeAsync(0);expect(load).toHaveBeenCalledTimes(4);expect(c.age("bridge:a")).toBe(0);
});

it("a suspended mobile refresh retries on pageshow immediately and retains its snapshot",async()=>{
 vi.useFakeTimers();const c=cache();let reject!:(e:unknown)=>void;
 const load=vi.fn().mockResolvedValueOnce("cached").mockImplementationOnce(()=>new Promise((_r,j)=>reject=j)).mockResolvedValue("resumed");
 await c.read("bridge:resume",load,2000);await vi.advanceTimersByTimeAsync(2000);
 Object.defineProperty(document,"visibilityState",{configurable:true,value:"hidden"});reject(new DOMException("ROUTER_READ_SUSPENDED","AbortError"));await vi.advanceTimersByTimeAsync(0);expect(c.peek("bridge:resume")).toBe("cached");
 Object.defineProperty(document,"visibilityState",{configurable:true,value:"visible"});window.dispatchEvent(new Event("pageshow"));await vi.advanceTimersByTimeAsync(0);
 expect(c.peek("bridge:resume")).toBe("resumed");expect(load).toHaveBeenCalledTimes(3);
});

it("foreground readers refresh immediately even behind two stalled background warmups",async()=>{
 vi.useFakeTimers();const c=cache();Object.defineProperty(document,"visibilityState",{configurable:true,value:"visible"});
 let finishA!:(v:string)=>void,finishB!:(v:string)=>void;
 c.warm("bridge:background-a",()=>new Promise<string>(r=>finishA=r));c.warm("bridge:background-b",()=>new Promise<string>(r=>finishB=r));await vi.advanceTimersByTimeAsync(1000);
 c.put("chat:current","cached");c.subscribe("chat:current",()=>{});const load=vi.fn().mockResolvedValue("latest");expect(await c.read("chat:current",load)).toBe("cached");
 window.dispatchEvent(new Event("pageshow"));await vi.advanceTimersByTimeAsync(0);expect(c.peek("chat:current")).toBe("latest");expect(load).toHaveBeenCalledOnce();finishA("a");finishB("b");await vi.advanceTimersByTimeAsync(0);
});

it("prunes expired inactive presentation without deleting active readers or native history",async()=>{vi.useFakeTimers();const c=cache();c.put("chat:old",{text:"preview"});await c.read("chat:old",async()=>({text:"preview"}));const now=Date.now();vi.setSystemTime(now+8*24*60*60*1000);await vi.advanceTimersByTimeAsync(1000);expect(c.peek("chat:old")).toBeUndefined();expect(c.stats().retentionDays).toBe(7);});

it('keeps command receipt bodies out of persisted chat previews and removes legacy cached copies',async()=>{vi.useFakeTimers();const c=cache();c.setScope('device:receipt');c.put('chat:ordered-v5:one',{watch:{threadId:'one'},replies:[{id:'pending',status:'UNKNOWN',text:'private unsent payload',options:{attachments:['file']}}],publicMessages:[{id:'native',text:'actual transcript'}]});await vi.advanceTimersByTimeAsync(250);const raw=localStorage.getItem('agbrio.private-read-cache.v1')!;expect(raw).not.toContain('private unsent payload');expect(raw).toContain('actual transcript');c.dispose();localStorage.setItem('agbrio.private-read-cache.v1',JSON.stringify({scope:'device:receipt',rows:[{key:'chat:ordered-v5:one',at:Date.now(),value:{watch:{threadId:'one'},replies:[{text:'legacy unsent payload'}]}}]}));const reopened=cache();reopened.setScope('device:receipt');expect(reopened.peek<{replies:unknown[]}>('chat:ordered-v5:one')?.replies).toEqual([]);await vi.advanceTimersByTimeAsync(250);expect(localStorage.getItem('agbrio.private-read-cache.v1')).not.toContain('legacy unsent payload');});

it("inactive conversation caches slow down while the visible chat keeps its cadence",async()=>{
 vi.useFakeTimers();const c=cache();const hidden=vi.fn().mockResolvedValue("hidden"),visible=vi.fn().mockResolvedValue("visible");
 await c.read("chat:hidden",hidden,5000);await c.read("chat:visible",visible,5000);const unsubscribe=c.subscribe("chat:visible",()=>{});
 await vi.advanceTimersByTimeAsync(10000);expect(hidden).toHaveBeenCalledTimes(1);expect(visible.mock.calls.length).toBeGreaterThanOrEqual(3);
 await vi.advanceTimersByTimeAsync(20000);expect(hidden).toHaveBeenCalledTimes(2);unsubscribe();
});
it('writes continuous refreshes out once instead of copying everything each time',async()=>{vi.useFakeTimers();const set=vi.fn(),c=new ReadModelCache(()=>({getItem:()=>null,setItem:set,removeItem:()=>{}} as unknown as Storage));caches.push(c);c.setScope('device:busy');
 await vi.advanceTimersByTimeAsync(300);set.mockClear();for(let i=0;i<40;i++){c.put('chat:a',{text:`v${i}`});await vi.advanceTimersByTimeAsync(500);}
 expect(set.mock.calls.length).toBeLessThanOrEqual(3);await vi.advanceTimersByTimeAsync(10000);expect(set.mock.lastCall![1]).toContain('v39');
});
it('keeps only the latest conversations after they are left, and never an open one',async()=>{vi.useFakeTimers();const c=cache();const stop=c.subscribe('chat:open',()=>{});c.put('chat:open','body');c.warm('bridge:start',async()=>'x');
 for(let i=0;i<30;i++){c.put(`chat:${i}`,'body');await vi.advanceTimersByTimeAsync(10);}await vi.advanceTimersByTimeAsync(2000);
 expect(c.peek('chat:open')).toBe('body');expect(c.peek('chat:29')).toBe('body');expect(c.peek('chat:0')).toBeUndefined();expect([...Array(30).keys()].filter(i=>c.peek(`chat:${i}`)).length).toBe(12);stop();
});
