// Lets phones and other computers in the same network play: node scripts/lan.mjs <address of this computer>
// It sends out the version without Bevy and passes on the game's connection to the SpacetimeDB server, which itself
// stays closed to the network, because anyone who reaches it directly could put databases on it.
import http from 'node:http'
import net from 'node:net'
import { readFile } from 'node:fs/promises'

const host = process.argv[2], port = 3181
const database = { host: '127.0.0.1', port: 3100 }
const dist = new URL('../dist/', import.meta.url)
const files = {
  '/light.html': 'text/html; charset=utf-8',
  '/star-skirmishers-light.js': 'text/javascript',
  '/star-skirmishers-light_bg.wasm': 'application/wasm',
  '/sounds.bin': 'application/octet-stream',
}
if (!net.isIPv4(host ?? '')) throw Error('Give the address of this computer in the network, such as 192.168.1.20.')
const pathOf = request => request.url.split('?')[0]

const server = http.createServer(async (request, response) => {
  const path = pathOf(request)
  // The game asks for this before it connects as a player who was here before.
  if (request.method === 'POST' && path === '/v1/identity/websocket-token') {
    const { authorization = '' } = request.headers
    const onward = http.request({ ...database, method: 'POST', path, headers: { authorization } }, answer => {
      response.writeHead(answer.statusCode, { 'content-type': answer.headers['content-type'] ?? 'text/plain' })
      answer.pipe(response)
    })
    onward.on('error', () => response.writeHead(502).end())
    return onward.end()
  }
  // Without the setting, the game would look for its server on the phone.
  if (path === '/') return response.writeHead(302, { location: `/light.html?server=http://${host}:${port}` }).end()
  if (request.method !== 'GET' || !files[path]) return response.writeHead(404).end('There is no such file.')
  try {
    const body = await readFile(new URL('.' + path, dist))
    response.writeHead(200, { 'content-type': files[path], 'cache-control': 'no-cache' }).end(body)
  } catch {
    response.writeHead(404).end('The game is not built yet. Run scripts/build-web.ps1.')
  }
})
server.on('upgrade', (request, socket, head) => {
  socket.on('error', () => socket.destroy())
  if (pathOf(request) !== '/v1/database/star-skirmishers-rust/subscribe') return socket.destroy()
  const onward = net.connect(database, () => {
    const headers = []
    for (let i = 0; i < request.rawHeaders.length; i += 2) headers.push(`${request.rawHeaders[i]}: ${request.rawHeaders[i + 1]}`)
    onward.write(`GET ${request.url} HTTP/1.1\r\n${headers.join('\r\n')}\r\n\r\n`)
    onward.write(head)
    socket.pipe(onward).pipe(socket)
  })
  // Small messages must leave at once, or keys arrive late.
  onward.setNoDelay(true)
  socket.setNoDelay(true)
  onward.on('error', () => socket.destroy())
  onward.on('close', () => socket.destroy())
  socket.on('close', () => onward.destroy())
})
server.listen(port, host, () => console.log(`Phones in the same network can play at http://${host}:${port}/`))
