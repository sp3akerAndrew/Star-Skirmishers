// Lets one player's connection stall on purpose, to see what the game does then: play.ps1 -Stall starts this.
// The page shows two games. The large one is yours and its connection goes through here. The small one plays by itself.
import http from 'node:http'
import net from 'node:net'
import { readFile } from 'node:fs/promises'

const port = 3182, database = { host: '127.0.0.1', port: 3100 }
const files = {
  '/': ['./stall.html', 'text/html; charset=utf-8'],
  '/light.html': ['../dist/light.html', 'text/html; charset=utf-8'],
  '/star-skirmishers-light.js': ['../dist/star-skirmishers-light.js', 'text/javascript'],
  '/star-skirmishers-light_bg.wasm': ['../dist/star-skirmishers-light_bg.wasm', 'application/wasm'],
  '/sounds.bin': ['../dist/sounds.bin', 'application/octet-stream'],
}
const pathOf = request => request.url.split('?')[0]
const wait = ms => new Promise(done => setTimeout(done, ms))

let until = 0
const stalled = () => Date.now() < until

const server = http.createServer(async (request, response) => {
  const path = pathOf(request)
  if (request.method === 'POST' && path === '/stall') {
    const seconds = Number(new URL(request.url, 'http://x').searchParams.get('seconds'))
    until = Date.now() + Math.min(60, Math.max(0, seconds || 0)) * 1000
    return response.writeHead(204).end()
  }
  // The network is down for everything else, too.
  while (stalled()) await wait(50)
  if (path.startsWith('/v1/')) {
    const { authorization = '' } = request.headers
    const onward = http.request({ ...database, method: request.method, path, headers: { authorization } }, answer => {
      response.writeHead(answer.statusCode, { 'content-type': answer.headers['content-type'] ?? 'text/plain' })
      answer.pipe(response)
    })
    onward.on('error', () => response.writeHead(502).end())
    return onward.end()
  }
  if (!files[path]) return response.writeHead(404).end('There is no such file.')
  const [file, type] = files[path]
  try {
    const body = await readFile(new URL(file, import.meta.url))
    response.writeHead(200, { 'content-type': type, 'cache-control': 'no-cache' }).end(request.method === 'HEAD' ? undefined : body)
  } catch {
    response.writeHead(404).end('The game is not built yet. Run scripts/build-web.ps1.')
  }
})

// Passes data on in order. What piled up during a stall follows within about a second, like over a real network.
function pass(from, to) {
  let queue = [], timer
  const drain = () => {
    if (stalled()) return
    let most = Math.max(6, Math.ceil(queue.length / 8))
    while (most-- && queue.length) to.write(queue.shift())
    if (!queue.length) timer = clearInterval(timer)
  }
  from.on('data', chunk => {
    if (!stalled() && !queue.length) return to.write(chunk)
    queue.push(chunk)
    timer ??= setInterval(drain, 50)
  })
  from.on('error', () => to.destroy())
  from.on('close', () => { clearInterval(timer); to.destroy() })
}
server.on('upgrade', (request, socket, head) => {
  const onward = net.connect(database, () => {
    const headers = []
    for (let i = 0; i < request.rawHeaders.length; i += 2) headers.push(`${request.rawHeaders[i]}: ${request.rawHeaders[i + 1]}`)
    onward.write(`GET ${request.url} HTTP/1.1\r\n${headers.join('\r\n')}\r\n\r\n`)
    onward.write(head)
  })
  onward.setNoDelay(true)
  socket.setNoDelay(true)
  pass(socket, onward)
  pass(onward, socket)
})
server.listen(port, '127.0.0.1', () => console.log(`Stalls can be tried at http://127.0.0.1:${port}/`))
