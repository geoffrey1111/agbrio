/* agbrio-native-relay-v1 */
'use strict';
// Navigation only. No fetch, tokens, approvals or task/receipt commands.
const params=new URLSearchParams(location.search),event=params.get('event');
const valid=params.size===1&&/^[1-9][0-9]{0,15}$/.test(event||'')&&Number.isSafeInteger(Number(event));
if(valid){
 const native=`agbrio://notifications/${event}`;
 document.getElementById('native').href=native;
 document.getElementById('native').hidden=false;
 document.getElementById('fallback').href=`/mobile/notifications?event=${event}`;
 location.href=native;
 document.getElementById('status').textContent='若未打开，请点下面按钮，或在 PWA 中查看。';
}else document.getElementById('status').textContent='通知链接无效，请在 PWA 通知记录中核对。';
