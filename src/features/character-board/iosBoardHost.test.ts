import {afterEach,expect,it,vi} from 'vitest';
import source from '../../../clients/ios/native/BoardHost.js?raw';
type HostWindow=Window&typeof globalThis&{AGLoad:(s:unknown,b:string,c:string,legacy?:boolean,channel?:string)=>void;AGAssetResult:(r:string,a:unknown)=>void;webkit:{messageHandlers:{boardAsset:{postMessage:ReturnType<typeof vi.fn>}}}};
function host(legacy=false){
 const w=window as HostWindow;
 const send=vi.fn();w.webkit={messageHandlers:{boardAsset:{postMessage:send}}};
 w.eval(source);
 w.AGLoad({html:'<html><head><base href="https://evil.invalid"><script src="evil.js"></script></head><body><img src="x.png"></body></html>',inline:{},assets:[{id:'allowed',path:'x.png'}]},'', '',legacy,'00000000-0000-4000-8000-000000000001');
 const frame=document.querySelector('iframe')!;
 const post=vi.spyOn(frame.contentWindow!,'postMessage');frame.dispatchEvent(new Event('load'));
 const channel=(post.mock.calls[0][0] as {channel:string}).channel;
 const message=(data:object,from:Window=frame.contentWindow!)=>window.dispatchEvent(new MessageEvent('message',{source:from,data:{channel,...data}}));
 return {send,frame,message};
}
afterEach(()=>{document.body.innerHTML='';vi.restoreAllMocks();});
it('keeps the published document opaque and removes unlisted executable dependencies',()=>{
 const {frame}=host();expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
 const doc=new DOMParser().parseFromString(frame.srcdoc,'text/html');
 expect(doc.querySelector('base')).toBeNull();expect(doc.querySelector('script[src]')).toBeNull();
 expect(doc.querySelector('meta[http-equiv]')?.getAttribute('content')).toContain("connect-src 'none'");
});
it('reads a listed asset once and rejects foreign frames and unlisted assets',()=>{
 const {message,send}=host();message({kind:'asset',id:'allowed',request:'1'},window);
 message({kind:'asset',id:'unknown',request:'2'});expect(send).not.toHaveBeenCalled();
 message({kind:'asset',id:'allowed',request:'3'});message({kind:'asset',id:'allowed',request:'3'});
 expect(send).toHaveBeenCalledTimes(1);expect(send.mock.calls[0][0].id).toBe('allowed');
});
it('published HTML cannot invoke review writes, and legacy review routes stay bounded',()=>{
 const first=host();first.message({kind:'review',request:'1',input:{method:'POST',route:'/api/submit',body:{}}});expect(first.send).not.toHaveBeenCalled();
 document.body.innerHTML='';const {message,send}=host(true);
 message({kind:'review',request:'a',input:{method:'POST',route:'/v1/mobile/codex-watches/chat',body:{}}});
 message({kind:'review',request:'b',input:{method:'POST',route:'/api/submit',body:'x'.repeat(66000)}});
 expect(send).not.toHaveBeenCalled();
 message({kind:'review',request:'c',input:{method:'POST',route:'/api/draft',body:{}}});
 expect(send).toHaveBeenCalledTimes(1);
});
it('limits concurrent asset transfers and starts the next queued read only after a result',()=>{
 const {message,send}=host();for(let i=0;i<7;i++)message({kind:'asset',id:'allowed',request:String(i)});
 expect(send).toHaveBeenCalledTimes(3);(window as HostWindow).AGAssetResult('0',{data:'',mime:'image/png'});
 expect(send).toHaveBeenCalledTimes(4);expect(send.mock.calls[3][0].request).toBe('3');
});
