// App-owned host for an opaque published HTML document. No Agbrio UI lives here.
(() => {
  const frame=document.createElement('iframe');
  frame.setAttribute('sandbox','allow-scripts');
  frame.style.cssText='position:fixed;inset:0;width:100%;height:100%;border:0';
  document.body.append(frame);
  let channel, snapshot;
  const pending=new Set();
  const queued=[], activeAssets=new Set();
  const pump=()=>{while(activeAssets.size<3&&queued.length){const m=queued.shift();activeAssets.add(m.request);window.webkit.messageHandlers.boardAsset.postMessage(m);}};
  const local=value=>{try{const u=new URL(value,'https://board.invalid/');return u.origin==='https://board.invalid'?decodeURIComponent(u.pathname.slice(1)):null;}catch{return null;}};
  window.AGLoad=(value,bridge,inputCss,legacy=false,channelId)=>{
    // Native supplies its UUID; this document does not require a secure-origin
    // randomUUID implementation in an about:blank WKWebView.
    snapshot=value;channel=channelId||crypto.randomUUID();
    snapshot.legacy=legacy;
    const doc=new DOMParser().parseFromString(value.html||'','text/html');
    doc.querySelectorAll('base,meta[http-equiv]').forEach(e=>e.remove());
    doc.querySelectorAll('script[src]').forEach(e=>{const text=(value.inline||{})[local(e.getAttribute('src'))];if(text===undefined){e.remove();return;}e.removeAttribute('src');e.textContent=text.replace(/<\/script/gi,'<\\/script');});
    doc.querySelectorAll('link[rel="stylesheet"]').forEach(e=>{const text=(value.inline||{})[local(e.getAttribute('href'))]||'',style=doc.createElement('style');style.textContent=text.replace(/<\/style/gi,'<\\/style');e.replaceWith(style);});
    const csp=doc.createElement('meta');csp.httpEquiv='Content-Security-Policy';csp.content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'none'; font-src data:; frame-src 'none'; form-action 'none'; base-uri 'none'";
    const script=doc.createElement('script');script.textContent=bridge;
    const style=doc.createElement('style');style.textContent=inputCss;
    doc.head.prepend(csp,script);doc.head.append(style);
    frame.onload=()=>frame.contentWindow.postMessage({kind:'init',channel,assets:value.assets,reviewReady:legacy},'*');
    frame.srcdoc='<!doctype html>'+doc.documentElement.outerHTML;
  };
  addEventListener('message',e=>{
    const m=e.data;
    if(e.source!==frame.contentWindow||!snapshot||m?.channel!==channel||typeof m.request!=='string'||m.request.length>64||pending.has(m.request))return;
    if(m.kind==='review'&&snapshot.legacy){
      const v=m.input;
      const allowed=v&&Object.keys(v).every(k=>['method','route','body','token'].includes(k))&&
        (v.method==='GET'&&v.route==='/api/reviews'||v.method==='POST'&&(v.route==='/api/draft'||v.route==='/api/submit'||/^\/api\/notify\/[0-9a-f-]{36}$/i.test(v.route)));
      if(!allowed||new TextEncoder().encode(JSON.stringify(v)).length>65536)return;
      pending.add(m.request);window.webkit.messageHandlers.boardAsset.postMessage({kind:'review',request:m.request,input:v});return;
    }
    if(m.kind!=='asset'||!snapshot.assets.some(a=>a.id===m.id))return;
    pending.add(m.request);
    queued.push({request:m.request,id:m.id,variant:m.variant||'original'});pump();
  });
  window.AGAssetResult=(request,asset)=>{if(!pending.delete(request))return;activeAssets.delete(request);frame.contentWindow.postMessage({kind:'assetResult',channel,request,asset,...(!asset?{error:'文件暂不可读，请稍后重新打开。'}:{})},'*');pump();};
  window.AGReviewResult=(request,response)=>{if(!pending.delete(request))return;frame.contentWindow.postMessage({kind:'reviewResult',channel,request,response},'*');};
})();
