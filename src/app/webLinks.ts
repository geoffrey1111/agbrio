import {invoke} from "@tauri-apps/api/core";

/** The desktop window is not a browser: any clicked web address opens in the computer's default one. */
export function openWebLinksInBrowser(open:(url:string)=>Promise<unknown>=url=>invoke("open_web_link",{url})){
 const click=(event:MouseEvent)=>{
  if(event.defaultPrevented||event.button>1)return;
  const link=(event.target as Element|null)?.closest?.("a[href]") as HTMLAnchorElement|null;
  if(!link||link.hasAttribute("download")||!/^https?:\/\//i.test(link.getAttribute("href")??""))return;
  event.preventDefault();void open(link.href).catch(()=>{});
 };
 document.addEventListener("click",click);document.addEventListener("auxclick",click);
 return ()=>{document.removeEventListener("click",click);document.removeEventListener("auxclick",click);};
}
