/**
 * Benchmark the real session-open decode path against lab sessions.
 *
 * Uses the production decoder (`scanZstdFrames` + `createZstdFrameDecoder`)
 * rather than a reimplementation, so an optimization can be compared on the
 * same measurement. Read-only: it never writes a session.
 *
 * Run from the fork root so the workspace tsconfig paths resolve:
 *   cd .scratch/dsh-source
 *   node_modules/.bin/tsx <this file> [--home DIR] [--runs N] [--json]
 */

import { readFile, readdir } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { performance } from 'node:perf_hooks'
import { createZstdFrameDecoder, scanZstdFrames } from '../../.scratch/dsh-source/packages/session/session-persistence-jsonl/src/zstd.ts'

interface Args {
  home: string
  runs: number
  json: boolean
  /** When set, decode only the frames needed for this many trailing lines. */
  tail?: number
}

function parseArgs(argv: readonly string[]): Args {
  const args: Args = { home: join(homedir(), '.dsh-lab'), runs: 3, json: false }
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i]
    if (flag === '--home') args.home = argv[++i] ?? args.home
    else if (flag === '--runs') args.runs = Number(argv[++i] ?? args.runs)
    else if (flag === '--json') args.json = true
    else if (flag === '--tail') args.tail = Number(argv[++i] ?? args.tail)
  }
  return args
}

async function findLogs(root: string): Promise<string[]> {
  const found: string[] = []
  const projects = await readdir(root, { withFileTypes: true })
  for (const project of projects) {
    if (!project.isDirectory()) continue
    const sessions = await readdir(join(root, project.name), { withFileTypes: true })
    for (const session of sessions) {
      if (!session.isDirectory()) continue
      for (const name of await readdir(join(root, project.name, session.name))) {
        if (name.endsWith('.jsonl.zstd')) found.push(join(root, project.name, session.name, name))
      }
    }
  }
  return found.sort()
}

interface Sample {
  readonly file: string
  readMs: number
  scanMs: number
  decodeMs: number
  parseMs: number
  compressedBytes: number
  plainBytes: number
  lines: number
  events: number
}

/**
 * One open-path pass. Without `tail`, decode every frame; with `tail`, walk
 * frames from the end until the accumulated plaintext holds that many lines,
 * which is the shape a tail-window reader would use.
 */
async function measure(file: string, tail?: number): Promise<Sample> {
  const t0 = performance.now()
  const buffer = await readFile(file)
  const readMs = performance.now() - t0

  const t1 = performance.now()
  const scan = scanZstdFrames(buffer)
  const scanMs = performance.now() - t1

  const t2 = performance.now()
  const plain: Buffer[] = []
  if (tail === undefined) {
    const decoder = createZstdFrameDecoder()
    try {
      // Each yielded buffer is only valid until the iterator advances, so copy.
      for (const chunk of decoder.decode(buffer, scan.frames)) plain.push(Buffer.from(chunk))
    } finally {
      decoder.close()
    }
  } else {
    // A decoder instance decodes once, so a tail reader opens one per frame.
    let seen = 0
    for (let i = scan.frames.length - 1; i >= 0 && seen < tail; i -= 1) {
      const frame = scan.frames[i]
      if (frame === undefined) break
      const decoder = createZstdFrameDecoder()
      let chunk: Buffer | undefined
      try {
        for (const part of decoder.decode(buffer, [frame])) chunk = Buffer.from(part)
      } finally {
        decoder.close()
      }
      if (chunk === undefined) continue
      plain.unshift(chunk)
      for (const byte of chunk) if (byte === 0x0a) seen += 1
    }
  }
  const joined = Buffer.concat(plain)
  const decodeMs = performance.now() - t2

  const t3 = performance.now()
  let lines = 0
  let events = 0
  let start = 0
  while (start < joined.length) {
    let end = joined.indexOf(0x0a, start)
    if (end < 0) end = joined.length
    if (end > start) {
      lines += 1
      const text = joined.toString('utf8', start, end)
      // Parse only to measure cost, never to retain: the value is dropped.
      if (JSON.parse(text) !== null) events += 1
    }
    start = end + 1
  }
  const parseMs = performance.now() - t3

  return {
    file,
    readMs,
    scanMs,
    decodeMs,
    parseMs,
    compressedBytes: buffer.length,
    plainBytes: joined.length,
    lines,
    events,
  }
}

function median(values: readonly number[]): number {
  const sorted = [...values].sort((a, b) => a - b)
  return sorted[Math.floor(sorted.length / 2)] ?? 0
}

async function main(): Promise<void> {
  const args = parseArgs(process.argv.slice(2))
  const logs = await findLogs(join(args.home, 'sessions'))
  if (logs.length === 0) throw new Error(`no session logs under ${args.home}/sessions`)

  const results: Sample[] = []
  for (const file of logs) {
    const runs: Sample[] = []
    for (let i = 0; i < args.runs + 1; i += 1) {
      const sample = await measure(file, args.tail)
      if (i > 0) runs.push(sample) // first pass is the cold warmup
    }
    results.push({
      ...runs[0],
      readMs: median(runs.map(r => r.readMs)),
      scanMs: median(runs.map(r => r.scanMs)),
      decodeMs: median(runs.map(r => r.decodeMs)),
      parseMs: median(runs.map(r => r.parseMs)),
    })
  }

  if (args.json) {
    process.stdout.write(`${JSON.stringify(results.map(r => ({
      file: r.file.replace(`${args.home}/sessions/`, ''),
      compressedMB: Number((r.compressedBytes / 1024 / 1024).toFixed(2)),
      plainMB: Number((r.plainBytes / 1024 / 1024).toFixed(1)),
      lines: r.lines,
      readMs: Math.round(r.readMs),
      scanMs: Math.round(r.scanMs),
      decodeMs: Math.round(r.decodeMs),
      parseMs: Math.round(r.parseMs),
      totalMs: Math.round(r.readMs + r.scanMs + r.decodeMs + r.parseMs),
    })), null, 2)}\n`)
    return
  }

  process.stdout.write(
    `${'compressed'.padStart(10)} ${'plain'.padStart(8)} ${'lines'.padStart(7)} `
    + `${'read'.padStart(6)} ${'scan'.padStart(6)} ${'decode'.padStart(7)} ${'parse'.padStart(7)} ${'total'.padStart(7)}\n`,
  )
  for (const r of results) {
    const total = r.readMs + r.scanMs + r.decodeMs + r.parseMs
    process.stdout.write(
      `${`${(r.compressedBytes / 1024 / 1024).toFixed(1)}MB`.padStart(10)} `
      + `${`${(r.plainBytes / 1024 / 1024).toFixed(0)}MB`.padStart(8)} `
      + `${String(r.lines).padStart(7)} `
      + `${`${Math.round(r.readMs)}ms`.padStart(6)} ${`${Math.round(r.scanMs)}ms`.padStart(6)} `
      + `${`${Math.round(r.decodeMs)}ms`.padStart(7)} ${`${Math.round(r.parseMs)}ms`.padStart(7)} `
      + `${`${Math.round(total)}ms`.padStart(7)}\n`,
    )
  }
}

await main()
