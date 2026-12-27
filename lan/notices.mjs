// Collects the license texts of the libraries inside the app, which their licenses ask us to pass on.
import {execFileSync} from 'node:child_process'
import {existsSync,readdirSync,readFileSync} from 'node:fs'
import {dirname,join} from 'node:path'

const isLicense=name=>/^(licen[sc]e|copying|copyright|notice|unlicense)/i.test(name)
function texts(dir){
  return readdirSync(dir,{withFileTypes:true}).filter(f=>f.isFile()&&isLicense(f.name)).map(f=>readFileSync(join(dir,f.name),'utf8').replace(/\r/g,'').trim())
}

export function notices(root,targets){
  const manifest=join(root,'lan','app','Cargo.toml'),parts=new Map()
  for(const target of targets){
    const {packages,resolve}=JSON.parse(execFileSync('cargo',['metadata','--locked','--format-version','1','--manifest-path',manifest,'--filter-platform',target],{maxBuffer:1<<28}))
    const used=new Set(resolve.nodes.map(n=>n.id))
    for(const p of packages)if(p.source&&used.has(p.id))parts.set(p.name+' '+p.version,{license:p.license||'see its source',by:p.authors.join(', '),source:`https://crates.io/crates/${p.name}/${p.version}`,texts:texts(dirname(p.manifest_path))})
  }
  // The JavaScript libraries inside the game page and the module.
  for(const base of [root,join(root,'spacetimedb')]){
    const {packages}=JSON.parse(readFileSync(join(base,'package-lock.json'),'utf8'))
    for(const [path,p] of Object.entries(packages)){
      if(!path||p.dev||p.optional||p.peer||!existsSync(join(base,path)))continue
      const name=path.split('node_modules/').at(-1)
      parts.set(name+' '+p.version,{license:p.license||'see its license text',by:'',source:`https://www.npmjs.com/package/${name}/v/${p.version}`,texts:texts(join(base,path))})
    }
  }
  // Many libraries share one text, so each text is printed once.
  const shared=new Map(),list=[]
  for(const [name,p] of [...parts].sort(([a],[b])=>a<b?-1:1)){
    const numbers=p.texts.map(text=>{if(!shared.has(text))shared.set(text,shared.size+1);return shared.get(text)})
    list.push(`${name}\n  License: ${p.license}${p.by?'\n  By: '+p.by:''}\n  Source code: ${p.source}\n  License text: ${numbers.join(', ')||'the standard text of the license named above'}`)
  }
  return `Star Skirmishers - Private Server contains the libraries below, unchanged. Their source code is at the addresses given.\nThe SpacetimeDB server has its own license in SpacetimeDB-LICENSE.txt.\n\n${list.join('\n\n')}\n`+
    [...shared].map(([text,n])=>`\n${'='.repeat(80)}\nLicense text ${n}\n${'='.repeat(80)}\n\n${text}\n`).join('')
}
