/**
 * Prove that a checkpoint-plus-tail read yields the same events as a full read.
 *
 * For each session with a projection checkpoint, this compares two ways of
 * producing "the events after the checkpoint watermark":
 *   full  - decode every frame, parse every line, filter seq > target
 *   tail  - decode trailing frames only, parse those lines, filter seq > target
 *
 * Read-only. Sessions are never written.
 *
 *   cd <workspace>/.scratch/dsh-source
 *   node_modules/.bin/tsx <workspace>/passkey-gateway/scripts/dsh-lab-tail-equivalence.mts
 */

import { createHash } from 'node:crypto'
import { readFile, readdir } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { performance } from 'node:perf_hooks'

import { collectTailFrames } from '../../.scratch/dsh-source/packages/session/session-persistence-jsonl/src/tail-frames.ts'
import {
  createZstdFrameDecoder,
  scanZstdFrames,
  type ZstdFrameRange,
} from '../../.scratch/dsh-source/packages/session/session-persistence-jsonl/src/zstd.ts'

const HOME = process.env.DSH_TAIL_HOME ?? join(homedir(), '.dsh')
const MAX_SESSIONS = Number(process.env.DSH_TAIL_LIMIT ?? 12)
const MAX_FRAMES = Number(process.env.DSH_TAIL_FRAMES ?? 800)
/**
 * Artificial lag for exercising the non-trivial path. Real checkpoints sit at
 * the log end, so `seq > watermark` is empty and the comparison proves little;
 * a lag forces events to be folded on top of the checkpoint.
 */
const LAG = Number(process.env.DSH_TAIL_LAG ?? 0)

/** Decode one frame; the backend's decoder is single-use, so mint one per frame. */
function decodeOne(buffer: Buffer, range: ZstdFrameRange): Buffer {
  const decoder = createZstdFrameDecoder()
  let plain = Buffer.alloc(0)
  try {
    for (const chunk of decoder.decode(buffer, [range])) plain = Buffer.from(chunk)
  } finally {
    decoder.close()
  }
  return plain
}

/** Parse the JSONL lines of one plaintext buffer, dropping malformed tails. */
function parseEvents(plain: Buffer): { seq: number; text: string }[] {
  const events: { seq: number; text: string }[] = []
  let start = 0
  while (start < plain.length) {
    let end = plain.indexOf(0x0a, start)
    if (end < 0) end = plain.length
    if (end > start) {
      const text = plain.toString('utf8', start, end)
      try {
        const value = JSON.parse(text) as { seq?: unknown }
        if (typeof value.seq === 'number') events.push({ seq: value.seq, text })
      } catch {
        // A torn final line is expected on an artifact still being appended.
      }
    }
    start = end + 1
  }
  return events
}

/** Locate a session's artifact under the persistence root. */
async function findLog(sessionId: string): Promise<string | undefined> {
  const projects = await readdir(join(HOME, 'sessions'))
  for (const project of projects) {
    const candidate = join(HOME, 'sessions', project, sessionId)
    try {
      const names = await readdir(candidate)
      const log = names.find(name => name.endsWith('.jsonl.zstd'))
      if (log !== undefined) return join(candidate, log)
    } catch {
      // Not this project.
    }
  }
  return undefined
}

/** Read the minimum checkpoint watermark from one cache document. */
async function readWatermark(file: string): Promise<number | undefined> {
  let record: unknown
  try {
    record = JSON.parse(await readFile(file, 'utf8'))
  } catch {
    return undefined
  }
  const rows = (record as { record?: { rows?: unknown } }).record?.rows
    ?? (record as { rows?: unknown }).rows
  if (rows === null || typeof rows !== 'object') return undefined
  const seqs = Object.values(rows as Record<string, { seq?: unknown }>)
    .map(row => row.seq)
    .filter((seq): seq is number => typeof seq === 'number')
  return seqs.length === 0 ? undefined : Math.min(...seqs)
}

function digest(events: readonly { seq: number; text: string }[]): string {
  const hash = createHash('sha256')
  for (const event of events) hash.update(`${event.seq}\u0000${event.text}\n`)
  return hash.digest('hex').slice(0, 16)
}

async function main(): Promise<void> {
  const cacheDir = join(HOME, 'storages/session_projcache/sessions')
  let cacheFiles: string[] = []
  try {
    cacheFiles = (await readdir(cacheDir)).filter(name => name.endsWith('.json')).sort()
  } catch {
    throw new Error(`no projection cache under ${cacheDir}`)
  }

  let compared = 0
  let mismatched = 0
  let unreached = 0
  let fullTotal = 0
  let tailTotal = 0

  for (const cacheFile of cacheFiles) {
    if (compared >= MAX_SESSIONS) break
    const sessionId = cacheFile.replace(/^session-/, '').replace(/\.json$/, '')
    const watermark = await readWatermark(join(cacheDir, cacheFile))
    if (watermark === undefined) continue
    const logPath = await findLog(sessionId)
    if (logPath === undefined) continue

    const buffer = await readFile(logPath)
    const { frames } = scanZstdFrames(buffer)

    // Full read: every frame, kept as the reference event list.
    const fullStart = performance.now()
    const fullParts: Buffer[] = []
    for (const range of frames) fullParts.push(decodeOne(buffer, range))
    const allEvents = parseEvents(Buffer.concat(fullParts))
    const fullMs = performance.now() - fullStart
    const lastSeq = allEvents.at(-1)?.seq
    if (lastSeq === undefined) continue
    const target = LAG > 0 ? Math.max(0, lastSeq - LAG) : watermark
    const fullAfter = allEvents.filter(e => e.seq > target)

    // Tail read: trailing frames until the checkpoint watermark is covered.
    const tailStart = performance.now()
    let decoded = 0
    const tailPlain = collectTailFrames({
      frames,
      maxFrames: MAX_FRAMES,
      decode: (range) => {
        decoded += 1
        return decodeOne(buffer, range)
      },
      satisfied: (_plain, added) => {
        const first = parseEvents(added)[0]
        return first !== undefined && first.seq <= target
      },
    })
    const tailAfter = tailPlain === undefined
      ? undefined
      : parseEvents(tailPlain).filter(e => e.seq > target)
    const tailMs = performance.now() - tailStart

    compared += 1
    fullTotal += fullMs
    tailTotal += tailMs

    if (tailAfter === undefined) {
      unreached += 1
      process.stdout.write(
        `${sessionId.slice(0, 8)} frames=${frames.length} target=${target} `
        + `UNREACHED(${decoded}/${MAX_FRAMES})\n`,
      )
      continue
    }

    const same = fullAfter.length === tailAfter.length
      && digest(fullAfter) === digest(tailAfter)
    if (!same) mismatched += 1
    process.stdout.write(
      `${sessionId.slice(0, 8)} frames=${frames.length} target=${target} used=${decoded} `
      + `events=${fullAfter.length}/${tailAfter.length} `
      + `full=${Math.round(fullMs)}ms tail=${Math.round(tailMs)}ms ${same ? 'SAME' : 'DIFF'}\n`,
    )
  }

  process.stdout.write(
    `\ncompared=${compared} mismatched=${mismatched} unreached=${unreached} `
    + `full=${Math.round(fullTotal)}ms tail=${Math.round(tailTotal)}ms `
    + `speedup=${tailTotal > 0 ? (fullTotal / tailTotal).toFixed(1) : 'n/a'}x\n`,
  )
}

await main()
