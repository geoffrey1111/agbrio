import {copyFileDirectory,copyFileReference} from "./localFileReference";
import {lazy,Suspense,useContext,useEffect,useMemo,useRef,useState} from "react";
import * as Dialog from "@radix-ui/react-dialog";
import {ArrowLeft,Copy,Download,Folder,X} from "lucide-react";
import {FilePreviewDepth} from './filePreviewContext';
import {t as uiText} from "../../i18n";
import {useBackLayer} from "../workbench/navigationHistory";
import {MarkdownMessage} from "./MarkdownMessage";
import type {FileInfo,MediaFile,MediaResolver} from "./messageMedia";
import {previewProblem} from "./filePreviewErrors";
import "./filePreview.css";

const OfficePreview=lazy(()=>import("./OfficePreview"));
const officeKinds:Record<string,"sheet"|"document">={xlsx:"sheet",xlsm:"sheet",docx:"document"};
const TEXT_LIMIT=1024*1024,FILE_LIMIT=8*1024*1024,LINES=20000;
type Loaded=MediaFile&{bytes?:Uint8Array;partial?:boolean};
const bytesOf=(file:Loaded)=>file.bytes??Uint8Array.from(atob(file.data),c=>c.charCodeAt(0));
async function readUrl(info:FileInfo,limit?:number):Promise<Loaded>{const response=await fetch(info.url!,limit?{headers:{Range:`bytes=0-${limit-1}`}}:undefined);if(!response.ok)throw Error((await response.json().catch(()=>null) as {error?:string}|null)?.error??"MEDIA_FILE_UNAVAILABLE");const bytes=new Uint8Array(await response.arrayBuffer());return {filename:info.filename,mime:info.mime,data:"",bytes:limit?bytes.slice(0,limit):bytes,partial:Boolean(limit)};}

const textExtensions=new Set("md txt csv json rs ts tsx js jsx py cs css html yaml yml toml log xml sql".split(" "));
export function fileExtension(name:string){return name.split(/[?#]/)[0].replace(/:\d+(?::\d+)?$/,'').split('.').pop()?.toLowerCase()??'';}
export function downloadMedia(file:MediaFile){const bytes=Uint8Array.from(atob(file.data),c=>c.charCodeAt(0));const url=URL.createObjectURL(new Blob([bytes],{type:file.mime}));const a=document.createElement('a');a.href=url;a.download=file.filename;a.click();setTimeout(()=>URL.revokeObjectURL(url),10000);}
/** RFC4180 quoted fields, including embedded newlines; bounded before rendering. */
export function csvRows(text:string){
 const rows:string[][]=[];let row:string[]=[],field='',quoted=false,closed=false;
 for(let i=0;i<text.length;i++){const c=text[i];if(c==='"'){if(quoted&&text[i+1]==='"'){field+='"';i++;}else if(quoted){quoted=false;closed=true;}else if(!field&&!closed)quoted=true;else throw Error('CSV_INVALID');}
 else if(!quoted&&(c===','||c==='\n'||c==='\r')){row.push(field);field='';closed=false;if(row.length>100)throw Error('CSV_LIMIT');if(c!==','){if(c==='\r'&&text[i+1]==='\n')i++;rows.push(row);row=[];if(rows.length>2000)throw Error('CSV_LIMIT');}}else{if(closed)throw Error('CSV_INVALID');field+=c;}}
 if(quoted)throw Error('CSV_INVALID');if(field||row.length||closed){row.push(field);rows.push(row);}if(row.length>100||rows.length>2000||rows.reduce((n,r)=>n+r.length,0)>100000)throw Error('CSV_LIMIT');return rows;
}
export function FilePreview({source,media,close}:{source:string|null;media:MediaResolver;close:()=>void}){
 const depth=useContext(FilePreviewDepth);
 const [file,setFile]=useState<Loaded|null>(null),[error,setError]=useState(''),[zoom,setZoom]=useState(1),[info,setInfo]=useState<FileInfo|null>(null),[retry,setRetry]=useState(0),[htmlSource,setHtmlSource]=useState(false);
 const body=useRef<HTMLDivElement>(null);
 const [copyStatus,setCopyStatus]=useState(''),[folderProblem,setFolderProblem]=useState('');
 const copiedPath=source?copyFileReference(info?.localPath??source,Boolean(info?.localPath)):null;
 const copiedDirectory=source?(info?.kind==='DIRECTORY'?copiedPath:copyFileDirectory(info?.localPath??source,Boolean(info?.localPath))):null;
 useBackLayer(Boolean(source),close);
 useEffect(()=>{let alive=true;if(!source){setFile(null);setInfo(null);return;}setFile(null);setInfo(null);setError('');setCopyStatus('');setFolderProblem('');setZoom(1);setHtmlSource(false);void(async()=>{const value=await media.inspect?.(source);if(!alive)return;if(value){setInfo(value);if(value.kind==='DIRECTORY'){if(media.openDirectory){await media.openDirectory(source);if(alive)close();}return;}const ext=fileExtension(value.filename);if(value.url){if(/^(?:image|video|audio)\//.test(value.mime)||ext==='pdf')return;if(officeKinds[ext]||ext==='svg'){if(value.size>FILE_LIMIT)return;const loaded=await readUrl(value);if(alive)setFile(loaded);return;}
  // Any other type is shown when its first bytes are really text; large text shows its beginning.
  if(!textExtensions.has(ext)||value.size>TEXT_LIMIT){const loaded=await readUrl(value,value.size>TEXT_LIMIT?TEXT_LIMIT/2:undefined);if(alive)setFile(loaded);return;}}else if(value.size>FILE_LIMIT)return;}const bytes=await media(source,true);if(alive)setFile(bytes);})().catch(reason=>{if(alive)setError(previewProblem(reason));});return()=>{alive=false;};},[source,media,retry]);
 const url=info?.url;
 const name=file?.filename??info?.filename;
 const mime=file?.mime??info?.mime;
 // On the computer the folder button opens the folder with the file selected; a phone can only copy its path.
 const showFolder=()=>{setFolderProblem('');void media.openDirectory!(source!,undefined,true).catch(reason=>setFolderProblem(previewProblem(reason)));};
 const streamError=()=>setError(uiText('文件读取失败或链接已过期，请重新读取；视频格式也可能不受当前设备支持。'));

 const decoded=useMemo(()=>{if(!file)return null;const ext=fileExtension(file.filename);if(file.mime.startsWith('image/'))return {kind:'image' as const,text:''};if(officeKinds[ext])return {kind:'office' as const,text:'',bytes:bytesOf(file)};if(!file.bytes&&!textExtensions.has(ext)&&ext!=='svg')return {kind:'download' as const,text:''};try{const bytes=bytesOf(file);if(bytes.length>TEXT_LIMIT&&ext!=='svg')return {kind:'download' as const,text:''};
  let text=file.partial?new TextDecoder('utf-8').decode(bytes):new TextDecoder('utf-8',{fatal:true}).decode(bytes),cut=Boolean(file.partial);if(text.includes('\0'))return {kind:'download' as const,text:''};if(cut)text=text.slice(0,text.lastIndexOf('\n')+1||undefined);
  // An <img> never runs scripts or loads anything the drawing refers to.
  if(ext==='svg')return {kind:'svg' as const,text:`data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`};
  if(ext==='json'&&!cut){try{text=JSON.stringify(JSON.parse(text),null,2);}catch{/* Preserve invalid JSON verbatim. */}}const lines=text.split('\n');if(lines.length>LINES){text=lines.slice(0,LINES).join('\n');cut=true;}return {kind:cut?'text' as const:ext==='md'?'markdown' as const:ext==='csv'?'csv' as const:ext==='html'||ext==='htm'?'html' as const:'text' as const,text,cut};}catch{return {kind:'download' as const,text:''};}},[file]);
 const csv=useMemo(()=>{if(decoded?.kind!=='csv')return null;try{return csvRows(decoded.text);}catch{return null;}},[decoded]);
 const related=useMemo<MediaResolver>(()=>Object.assign((path:string,requested?:boolean,parents?:string[])=>media(path,requested,[...(source?[source]:[]),...(parents??[])]),{scopeKey:`${media.scopeKey??''}:${source}`,inspect:media.inspect?(path:string,parents?:string[])=>media.inspect!(path,[...(source?[source]:[]),...(parents??[])]):undefined,openDirectory:media.openDirectory?(path:string,parents?:string[],containing?:boolean)=>media.openDirectory!(path,[...(source?[source]:[]),...(parents??[])],containing):undefined}),[source,media]);
 useEffect(()=>{if(decoded?.kind==='text'){const line=Number(source?.match(/(?:#L|:)(\d+)(?::\d+)?$/)?.[1]);if(line)body.current?.querySelector(`[data-line="${line}"]`)?.scrollIntoView?.({block:'center'});}else body.current?.scrollTo?.(0,0);},[decoded,source]);
 return <Dialog.Root open={Boolean(source)} onOpenChange={open=>{if(!open)close();}}><Dialog.Portal><Dialog.Overlay className="r2-image-overlay"/><Dialog.Content className="agbrio-file-preview" aria-describedby={undefined}>
  <FilePreviewDepth.Provider value={depth+1}><header>{depth>0&&<button type="button" aria-label={uiText('返回上一文件')} title={uiText('返回上一文件')} onClick={close}><ArrowLeft size={20}/></button>}<Dialog.Title title={name}>{name??uiText('文件预览')}</Dialog.Title>{url&&<a href={`${url}?download=1`} download={name} aria-label={uiText('下载文件')}><Download size={20}/></a>}{file&&!url&&<button type="button" aria-label={uiText('下载文件')} onClick={()=>downloadMedia(file)}><Download size={20}/></button>}{source&&<button type="button" aria-label={uiText('复制文件路径')} title={copyStatus||uiText('复制文件路径')} onClick={()=>void navigator.clipboard.writeText(copiedPath??'').then(()=>setCopyStatus(uiText('已复制路径'))).catch(()=>setCopyStatus(uiText('复制失败')))}><Copy size={20}/></button>}{source&&media.openDirectory?<button type="button" aria-label={uiText('打开所在文件夹')} title={uiText('打开所在文件夹')} onClick={showFolder}><Folder size={20}/></button>:copiedDirectory&&<button type="button" aria-label={uiText('复制所在目录')} title={copyStatus||uiText('复制所在目录')} onClick={()=>void navigator.clipboard.writeText(copiedDirectory).then(()=>setCopyStatus(uiText('已复制路径'))).catch(()=>setCopyStatus(uiText('复制失败')))}><Folder size={20}/></button>}<Dialog.Close asChild><button type="button" aria-label={uiText('关闭预览')}><X size={20}/></button></Dialog.Close></header>
  <div className="agbrio-file-body" ref={body} tabIndex={0}>
   {folderProblem&&<p role="status">{folderProblem}</p>}
   {error?<div role="alert"><p>{error}</p><button onClick={()=>setRetry(v=>v+1)}>{uiText('重新读取文件')}</button></div>:info?.kind==='DIRECTORY'?<p>{uiText('这是电脑上的文件夹，请在桌面端点击打开。')}</p>:url&&mime?.startsWith('video/')?<video controls playsInline preload="metadata" src={url} onError={streamError}/>:url&&mime?.startsWith('audio/')?<audio controls preload="metadata" src={url} onError={streamError}/>:url&&mime?.startsWith('image/')?<img className="agbrio-file-image" src={url} alt={name} onError={streamError}/>:info&&!file?<div><p>{name} · {(info.size/1024/1024).toFixed(1)} MB</p><p>{uiText('此文件可下载后查看。')}</p>{url&&<a href={`${url}?download=1`} download={name}>{uiText('下载文件')}</a>}{media.openDirectory&&<button onClick={showFolder}>{uiText('打开所在文件夹')}</button>}</div>:!file?<p role="status">{uiText('正在读取文件…')}</p>:decoded?.kind==='image'?<><div className="agbrio-file-image-tools"><button onClick={()=>setZoom(v=>Math.max(1,v-.5))} disabled={zoom===1} aria-label={uiText('缩小图片')}>−</button><button onClick={()=>setZoom(1)}>{uiText('适应屏幕')}</button><button onClick={()=>setZoom(v=>Math.min(4,v+.5))} disabled={zoom===4} aria-label={uiText('放大图片')}>+</button></div><img className="agbrio-file-image" src={`data:${file.mime};base64,${file.data}`} alt={file.filename} style={{width:`${zoom*100}%`,maxWidth:'none'}}/></>:decoded?.kind==='svg'?<img className="agbrio-file-image agbrio-file-svg" src={decoded.text} alt={name}/>:decoded?.kind==='office'?<Suspense fallback={<p role="status">{uiText('正在读取文件…')}</p>}><OfficePreview key={source} bytes={decoded.bytes!} kind={officeKinds[fileExtension(file.filename)]}/></Suspense>:decoded?.kind==='html'&&!htmlSource?<><div className="agbrio-file-tabs"><p className="agbrio-file-note">{uiText('网页里的脚本已关闭，互动内容请在电脑上打开。')}</p><button type="button" onClick={()=>setHtmlSource(true)}>{uiText('看源码')}</button></div><iframe className="agbrio-file-html" sandbox="" referrerPolicy="no-referrer" srcDoc={decoded.text} title={name}/></>:decoded?.kind==='markdown'?<MarkdownMessage text={decoded.text} media={related}/>:decoded?.kind==='csv'&&csv?<table className="agbrio-file-csv"><tbody>{csv.map((row,i)=><tr key={i}>{row.map((cell,j)=><td key={j}>{cell}</td>)}</tr>)}</tbody></table>:decoded?.kind==='text'||decoded?.kind==='csv'||decoded?.kind==='html'?<>{decoded.kind==='html'&&<div className="agbrio-file-tabs"><button type="button" onClick={()=>setHtmlSource(false)}>{uiText('看页面')}</button></div>}{decoded.cut&&<p className="agbrio-file-note">{uiText('文件较大，只显示开头部分。完整内容请下载查看。')}</p>}{decoded.kind==='csv'&&<p>{uiText('表格较大或格式不完整，显示原文。')}</p>}<pre className="agbrio-file-code">{decoded.text.split('\n').map((line,i)=><span data-line={i+1} key={i}><span aria-hidden="true" className="agbrio-file-line">{i+1}</span>{line}{'\n'}</span>)}</pre></>:<div><p>{uiText('此文件暂不支持内置预览，可下载后查看。')}</p>{media.openDirectory&&<button onClick={showFolder}>{uiText('打开所在文件夹')}</button>}</div>}
  </div>
 </FilePreviewDepth.Provider></Dialog.Content></Dialog.Portal></Dialog.Root>;
}
