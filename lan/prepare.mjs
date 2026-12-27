// Collects everything the private server app carries inside it: the SpacetimeDB server, the built module and the game page.
// Usage: node prepare.mjs [windows|macos]   (the default is this computer's system)
import {createHash} from 'node:crypto'
import {execFileSync} from 'node:child_process'
import {chmodSync,copyFileSync,existsSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs'
import {dirname,join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {notices} from './notices.mjs'

const version='2.19.0'
// From the release page. A download that differs is refused.
const releases={
  windows:[{file:'spacetime-x86_64-pc-windows-msvc.zip',sha256:'6531adb09cbce0447ff00ae02abfdd95d20725bceb3717bf777c49fa08e9a4ff'}],
  macos:[
    {file:'spacetime-aarch64-apple-darwin.tar.gz',sha256:'a63ec3e14e7671bf5b76450c0c714b85dd53e8389cb18846cbd85096508c411f'},
    {file:'spacetime-x86_64-apple-darwin.tar.gz',sha256:'00814985ac09171b7a976138a684e4b00e4f8988d8ecb792fe4c0b10fec0616c'}
  ]
}
const licenseHash='a9e87e4e8546e45169d282976a1e2a92f9704de27bd2dd1082abafbda8e8b503'

const lan=dirname(fileURLToPath(import.meta.url)),root=dirname(lan)
const cache=join(lan,'.cache'),binaries=join(lan,'app','binaries'),files=join(lan,'app','files')
const system=process.argv[2]||{win32:'windows',darwin:'macos'}[process.platform]
if(!releases[system])throw Error('The private server app is built for windows or macos.')
const run=(command,args,options={})=>execFileSync(command,args,{stdio:'inherit',cwd:root,...options})
for(const dir of [cache,binaries,files])mkdirSync(dir,{recursive:true})

async function download(url,sha256,path){
  const hash=data=>createHash('sha256').update(data).digest('hex')
  if(existsSync(path)&&hash(readFileSync(path))===sha256)return path
  console.log('Downloading '+url)
  const response=await fetch(url)
  if(!response.ok)throw Error(url+' answered '+response.status)
  const data=Buffer.from(await response.arrayBuffer())
  if(hash(data)!==sha256)throw Error(url+' does not match its expected checksum')
  writeFileSync(path,data)
  return path
}

// The server, under its own name so that it is never mistaken for a developer's own SpacetimeDB.
const exe=system==='windows'?'.exe':''
const unpacked=[]
for(const {file,sha256} of releases[system]){
  const archive=await download(`https://github.com/clockworklabs/SpacetimeDB/releases/download/v${version}/${file}`,sha256,join(cache,file))
  const dir=join(cache,file.replace(/\.(zip|tar\.gz)$/,''))
  rmSync(dir,{recursive:true,force:true});mkdirSync(dir)
  // Windows' own tar can read zip files. The one in Git Bash cannot.
  run(process.platform==='win32'?join(process.env.SystemRoot,'System32','tar.exe'):'tar',['-xf',archive,'-C',dir])
  unpacked.push(dir)
}
const servers=unpacked.map(dir=>join(dir,'spacetimedb-standalone'+exe))
if(system==='windows')copyFileSync(servers[0],join(binaries,'star-skirmishers-server-x86_64-pc-windows-msvc.exe'))
else{
  const names=['aarch64-apple-darwin','x86_64-apple-darwin','universal-apple-darwin'].map(t=>join(binaries,'star-skirmishers-server-'+t))
  copyFileSync(servers[0],names[0]);copyFileSync(servers[1],names[1])
  run('lipo',['-create',...servers,'-output',names[2]])
  for(const name of names)chmodSync(name,0o755)
}
copyFileSync(await download(`https://raw.githubusercontent.com/clockworklabs/SpacetimeDB/v${version}/LICENSE.txt`,licenseHash,join(cache,'LICENSE.txt')),join(files,'SpacetimeDB-LICENSE.txt'))

writeFileSync(join(files,'Library-Licenses.txt'),notices(root,system==='windows'?['x86_64-pc-windows-msvc']:['aarch64-apple-darwin','x86_64-apple-darwin']))

// The module.
const cli=join(unpacked[system==='macos'&&process.arch==='x64'?1:0],'spacetimedb-cli'+exe)
run(cli,['build','-p','spacetimedb'])
copyFileSync(join(root,'spacetimedb','dist','bundle.js'),join(files,'module.js'))

// The game, connecting to whichever computer served it.
const page=join(root,'Star_Skirmishers_1.11.html'),kept=existsSync(page)&&readFileSync(page)
run(process.execPath,['build.mjs'],{env:{...process.env,SS_SERVER:'page',SS_DATABASE:'star-skirmishers'}})
copyFileSync(page,join(files,'game.html'))
if(kept)writeFileSync(page,kept);else rmSync(page)
console.log('Ready. Build the app with: npm run tauri build')
