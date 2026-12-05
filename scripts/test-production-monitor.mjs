// Real original-entry integration, isolated copies and dynamically assigned ports.
import fs from 'node:fs/promises';
import path from 'node:path';
import http from 'node:http';
import assert from 'node:assert/strict';
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
import {pathToFileURL} from 'node:url';
const exec=promisify(execFile);
const [rootArg,binaryArg]=process.argv.slice(2);
assert(rootArg&&binaryArg,'Usage: test-production-monitor.mjs <isolated run directory> <Rust test executable>');
const root=path.resolve(rootArg),binary=path.resolve(binaryArg);
assert(root.replaceAll('\\','/').startsWith('D:/desktop/临时处理/链路存活提醒_01a22f5c/'));
const chainSource='D:/desktop/游戏开发诊断/开发诊断/生产链路';
const launcherSource='D:/desktop/card/Docs/character_art/角色制作看板/启动看板.ps1';
const chain=path.join(root,'chain'),board=path.join(root,'board');
await fs.mkdir(chain,{recursive:true});await fs.mkdir(board,{recursive:true});
for(const entry of await fs.readdir(chainSource,{withFileTypes:true}))if(entry.isFile()&&/\.(mjs|css|html)$/.test(entry.name))await fs.copyFile(path.join(chainSource,entry.name),path.join(chain,entry.name));
const {fixture}=await import(pathToFileURL(path.join(chainSource,'workbench.test.mjs')));
await fixture(chain);
const launcher=path.join(board,'启动看板.ps1');await fs.copyFile(launcherSource,launcher);
const freePort=()=>new Promise(resolve=>{const s=http.createServer();s.listen(0,'127.0.0.1',()=>{const port=s.address().port;s.close(()=>resolve(port));});});
const boardPort=await freePort(),chainPort=await freePort();assert.notEqual(boardPort,47816);assert.notEqual(chainPort,47817);
const config={enabled:true,rootThreadId:'10000000-0000-4000-8000-000000000001',escalationThreadId:'claude_code:10000000-0000-4000-8000-000000000002',members:['10000000-0000-4000-8000-000000000003'],launcher,chainRoot:chain,boardPort,chainPort,membersFile:path.join(chain,'members.json')};
const configPath=path.join(root,'config.json');await fs.writeFile(configPath,JSON.stringify(config));
await fs.writeFile(path.join(board,'server.mjs'),`import http from 'node:http';import path from 'node:path';import {fileURLToPath} from 'node:url';const root=path.dirname(fileURLToPath(import.meta.url)),port=Number(process.argv[2]);const s=http.createServer((req,res)=>{if(req.url==='/__test_stop'&&req.method==='POST'){res.end('stopping');s.close();s.closeIdleConnections();return}res.setHeader('content-type','application/json');res.end(JSON.stringify({service:'card-character-review-board',root,basePath:'/board',publicOrigin:'https://router.geoffreygroup.cc',publicAuthentication:'AGBRIO_DEVICE_SESSION',pid:process.pid}))});s.listen(port,'127.0.0.1');`);
const run=async(name)=>{const result=await exec(binary,['--ignored','--exact',`production_monitor::tests::${name}`],{windowsHide:true,timeout:90000,env:{...process.env,AGBRIO_CHAIN_FIXTURE_CONFIG:configPath}});await fs.writeFile(path.join(root,`${name}.log`),result.stdout+result.stderr);assert.match(result.stdout,/1 passed/);};
await run('isolated_missing_board_never_starts_it');
// Test-generated board only. Use the incumbent hidden process pattern; no live ports.
await exec('pwsh',['-NoProfile','-Command',`Start-Process -FilePath node -ArgumentList @('"${path.join(board,'server.mjs')}"','${boardPort}') -WindowStyle Hidden`],{windowsHide:true});
let ready=false;for(let i=0;i<30;i++){try{const h=await(await fetch(`http://127.0.0.1:${boardPort}/board/api/health`)).json();if(h.root===board){ready=true;break}}catch{}await new Promise(r=>setTimeout(r,100));}assert(ready);
let receipt;
try{await run('isolated_original_entry_recovers_chain_and_reuses_board');const health=await(await fetch(`http://127.0.0.1:${chainPort}/api/health`)).json();receipt={passed:true,boardPort,chainPort,boardPid:health.board.pid,checks:['missing board never started','missing chain recovered through original entry','chain root returned HTTP 200','board PID/start binding retained on reuse']};await fs.writeFile(path.join(root,'receipt.json'),JSON.stringify(receipt,null,2));console.log(JSON.stringify(receipt));}
finally{const health=await(await fetch(`http://127.0.0.1:${boardPort}/board/api/health`)).json();assert.equal(health.root,board);await fetch(`http://127.0.0.1:${boardPort}/__test_stop`,{method:'POST'});let stopped=false;for(let i=0;i<60;i++){try{await fetch(`http://127.0.0.1:${chainPort}/api/health`,{signal:AbortSignal.timeout(500)});}catch{stopped=true;break}await new Promise(r=>setTimeout(r,200));}assert(stopped,'test chain must exit with its own board');}
