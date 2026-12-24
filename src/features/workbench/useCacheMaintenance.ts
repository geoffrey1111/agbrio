import {useEffect} from 'react';
import {isTauri} from '@tauri-apps/api/core';
import {boardCache} from '../character-board/boardCache';

/** Old previews are dropped every hour. The computer clears unsent attachments by itself (attachment_cache::maintain). */
export function useCacheMaintenance(){useEffect(()=>{if(isTauri())boardCache.setScope('desktop:owner-local');const run=()=>{if(!document.hidden)void boardCache.pruneExpired();};run();const timer=setInterval(run,3600000);document.addEventListener('visibilitychange',run);return()=>{clearInterval(timer);document.removeEventListener('visibilitychange',run);};},[]);}
