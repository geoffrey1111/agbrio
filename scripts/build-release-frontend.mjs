import {readdir,readFile} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {build,loadConfigFromFile} from 'vite';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
const version=process.argv[2];
if(!/^\d+\.\d+\.\d+-rc\.\d+$/.test(version??''))throw Error('RELEASE_VERSION_REQUIRED');
process.env.VITE_AGBRIO_APP_VERSION=version;
// Reading the config below starts Vite's module runner, which sets NODE_ENV to development when it is
// unset. The build then ships the development React, whose timing records are never released.
process.env.NODE_ENV='production';
const {config}=await loadConfigFromFile({command:'build',mode:'production'},path.join(root,'vite.config.ts'),undefined,undefined,undefined,'runner');
const outDir=path.join(root,'.build-tmp/frontend');
await build({...config,root,configFile:false,mode:'production',cacheDir:path.join(root,'.build-tmp/vite-cache'),build:{...config.build,outDir,emptyOutDir:true}});
for(const file of await readdir(path.join(outDir,'assets')))if(file.endsWith('.js')&&(await readFile(path.join(outDir,'assets',file),'utf8')).includes('Referentially unequal but deeply equal'))throw Error('RELEASE_FRONTEND_IS_DEVELOPMENT_BUILD');
