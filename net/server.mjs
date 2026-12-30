// The game's only contact with SpacetimeDB. It turns server rows into plain values for src/online.mjs.
import {DbConnection,tables} from './bindings'

const first=table=>[...table.iter()][0]
const lower=tag=>tag[0].toLowerCase()+tag.slice(1)
const seconds=(from,to)=>Number(to.microsSinceUnixEpoch-from.microsSinceUnixEpoch)/1e6

/**
 * onChange runs once after each batch of updates, with every new snapshot in order.
 * onStatus gets 'ready', 'lost' while the connection is being restored, or 'failed'.
 */
export function connect({uri,database,token,onToken,onStatus,onChange}){
  let queued=false,ready=false,closed=false,fresh=[]
  const changed=()=>{
    if(queued)return
    queued=true
    // Wait until every table of the same transaction has been delivered.
    queueMicrotask(()=>{queued=false;if(!ready||closed)return;const rows=fresh;fresh=[];onChange(rows)})
  }
  const lost=(_,error,attempt)=>{if(closed)return;ready=false;onStatus(attempt===undefined?'failed':'lost')}
  // Without confirmed reads, news is shown as soon as it happens and not only once the server has stored it for good.
  const conn=DbConnection.builder().withUri(uri).withDatabaseName(database).withToken(token??undefined)
    .withConfirmedReads(false).withAutomaticReconnect({minDelayMs:500,maxDelayMs:3000})
    .onConnect((_,__,value)=>{onToken(value)}).onAutomaticReconnect((_,__,value)=>onToken(value))
    .onDisconnect(lost).onConnectError(lost).build()
  const db=conn.db,arrived=row=>{fresh.push(sight(row));changed()}
  db.mySnapshot.onInsert((_,row)=>arrived(row));db.mySnapshot.onUpdate((_,__,row)=>arrived(row))
  for(const table of [db.myMatch,db.mySeats,db.myFleet]){table.onInsert(changed);table.onUpdate?.(changed);table.onDelete(changed)}
  conn.subscriptionBuilder().onApplied(()=>{if(closed)return;ready=true;onStatus('ready');changed()})
    .onError(()=>{if(!closed)onStatus('failed')}).subscribe([tables.myMatch,tables.mySeats,tables.myFleet,tables.mySnapshot])
  return {
    match(){
      const m=first(db.myMatch)
      return m&&{code:m.code,phase:lower(m.phase.tag),history:[...m.history],replaying:m.replaying,winner:m.winner,ending:m.ending&&lower(m.ending.tag)}
    },
    seats:()=>[...db.mySeats.iter()].map(s=>({side:s.side,me:s.me,name:s.name,faction:s.faction,ready:s.ready,away:!!s.awayUntil})),
    fleet(){const f=first(db.myFleet);return f&&{base:JSON.parse(f.base),draft:JSON.parse(f.draft),lead:f.lead}},
    sight(){const row=first(db.mySnapshot);return row&&sight(row)},
    call:(reducer,args={})=>conn.reducers[reducer](args),
    close(){closed=true;conn.disconnect()}
  }
}

/** One call for a player who is not online. It rejects if the server refuses it or does not answer. */
export const callOnce=({uri,database,token,onToken},reducer,args)=>new Promise((done,fail)=>{
  let conn
  const end=(settle,value)=>{clearTimeout(timer);settle(value);conn?.disconnect()},timer=setTimeout(()=>end(fail,Error('no answer')),10000)
  conn=DbConnection.builder().withUri(uri).withDatabaseName(database).withToken(token??undefined)
    .onConnect((c,_,value)=>{onToken(value);c.reducers[reducer](args).then(()=>end(done),e=>end(fail,e))})
    .onConnectError((_,e)=>end(fail,e)).onDisconnect((_,e)=>end(fail,e??Error('disconnected'))).build()
})

const sight=row=>({...row,need:[...row.need],countdown:seconds(row.at,row.startsAt),sent:Number(row.at.microsSinceUnixEpoch)/1e6,foe:{...row.foe,tag:lower(row.foe.tag)}})
