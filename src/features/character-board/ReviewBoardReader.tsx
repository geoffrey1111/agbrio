import {useEffect,useRef,useState} from 'react';
import {invoke,isTauri} from '@tauri-apps/api/core';import {t} from '../../i18n';import {UrlBoardFrame} from './UrlBoardFrame';
/** A page served by the owner's own registered local service: a review board, or the production
 * chain, which opens only on that computer. Static boards stay opaque. */
export function ReviewBoardReader({id,active,kind='REVIEW'}:{id:string;active:boolean;kind?:'REVIEW'|'CHAIN'}){const[src,setSrc]=useState<string|null>(null),[error,setError]=useState(false),[attempt,setAttempt]=useState(0);
 useEffect(()=>{let alive=true;setSrc(null);const load=isTauri()?invoke<string>('review_board_desktop_url',{id}):Promise.resolve(new URL(`/v1/mobile/review-boards/${encodeURIComponent(id)}/frame/`,location.origin).href);void load.then(url=>{if(alive){setError(false);setSrc(url);}}).catch(()=>{if(alive)setError(true)});return()=>{alive=false}},[id,attempt]);
 // The service comes back by itself after a restart; the page follows without a click.
 useEffect(()=>{if(!error||!active)return;const timer=setTimeout(()=>setAttempt(n=>n+1),5000);return()=>clearTimeout(timer);},[error,active,attempt]);
 // The frame cannot read the chain's page, so a load that met the service restarting would keep
 // showing its raw error. Ask again once loaded; if the page no longer opens, wait and reopen it.
 const request=useRef(0);request.current=attempt;
 function confirmChain(){if(kind!=='CHAIN'||!isTauri())return;const asked=attempt;void invoke<string>('review_board_desktop_url',{id}).catch(()=>{if(request.current===asked){setSrc(null);setError(true);}});}
 return src?<UrlBoardFrame src={src} active={active} internalOnly onLoaded={confirmChain}/>:<p role="status">{t(error?kind==='CHAIN'?'生产链路的服务还没起来，正在自动重试。':'原审批服务暂不可用，请保持电脑上的看板服务运行。':'正在读取看板…')}</p>;
}
