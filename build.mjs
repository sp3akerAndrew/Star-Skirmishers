import {readFileSync as get,writeFileSync as put} from 'node:fs'
import {build} from 'esbuild'
const read=path=>get(path,'utf8')
// Online play connects here. A local server is the default until the game has a host.
const server={uri:process.env.SS_SERVER||'ws://127.0.0.1:3000',database:process.env.SS_DATABASE||'star-skirmishers'}
// SS_SERVER=page connects to the address that served the page. The private server app is built that way.
const address=server.uri==='page'?`{uri:location.origin.replace(/^http/,'ws'),database:${JSON.stringify(server.database)}}`:JSON.stringify(server)
const net=await build({entryPoints:['net/server.mjs'],bundle:true,minify:true,write:false,format:'iife',globalName:'spacetime',platform:'browser',target:'es2022',legalComments:'none'})
const network=net.outputFiles[0].text.replace(/<\/script/gi,'<\\/script')+'\nconst onlineServer='+address
const code=[network,...['catalog','protocol','fleet','combat','cpu','draw','bay','modes','training','systems','online','app'].map(name=>read('src/'+name+'.mjs').replace(/^export /gm,'').replace(/^import .*$/gm,''))].join('\n;\n')
const art=Array.from({length:29},(_,i)=>i<6||i===12?null:'data:image/png;base64,'+get('art/'+i+'.png').toString('base64'))
put('Star_Skirmishers_1.11.html',read('shell.html').replace('//ART',()=>JSON.stringify(art)).replace('//PROGRAM',()=>code))
