// Build the DashScope provider plugin and pack it into the ZIP layout that
// Agent2API expects: pack.json + wasm.json + the Wasm entry + icons/licenses.
//
// Usage:
//   node scripts/build.mjs
//   AGENT2API_WASM_OUTPUT_DIR=dist node scripts/build.mjs
//
// Requires Rust with the `wasm32-unknown-unknown` target installed.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { dirname, extname, isAbsolute, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { zip } from './zip.mjs'

function collectIcons(source, directory) {
  if (directory == null) return []
  if (typeof directory !== 'string' || !directory || isAbsolute(directory) || /[\\:\0]/.test(directory)
    || directory.split('/').some(part => !part || part === '.' || part === '..')) {
    throw new Error('pack.json 的 icons 必须是包内相对目录')
  }
  const root = realpathSync(source)
  const folder = join(root, directory)
  if (!existsSync(folder) || !lstatSync(folder).isDirectory()) throw new Error('插件声明的图标目录不存在或不是普通目录')
  const location = relative(root, realpathSync(folder))
  if (isAbsolute(location) || location.split(/[\\/]/).includes('..')) throw new Error('图标目录不能指向插件目录之外')
  const extensions = new Set(['.png', '.webp', '.jpg', '.jpeg', '.svg'])
  const files = []
  let hasCover = false
  const walk = current => {
    for (const item of readdirSync(current, { withFileTypes: true })) {
      const path = join(current, item.name)
      if (item.isSymbolicLink() || /[\\:\0]/.test(item.name)) throw new Error('图标目录不能包含链接或非法文件名')
      if (item.isDirectory()) {
        walk(path)
      } else if (item.isFile() && extensions.has(extname(item.name).toLowerCase())) {
        const size = lstatSync(path).size
        if (size === 0 || size > 2 * 1024 * 1024) throw new Error(`图标不能为空或超过 2 MiB：${item.name}`)
        files.push([relative(root, path).split('\\').join('/'), readFileSync(path)])
        if (current === folder) hasCover = true
      }
    }
  }
  walk(folder)
  if (!hasCover) throw new Error('图标目录下缺少可显示的图片，请放入 logo.png 或其他受支持的图片')
  return files.sort(([a], [b]) => a.localeCompare(b))
}

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const manifest = JSON.parse(readFileSync(join(root, 'pack.json'), 'utf8'))
const permissions = readFileSync(join(root, 'wasm.json'))
const icons = collectIcons(root, manifest.icons)
const target = 'wasm32-unknown-unknown'
const entry = manifest.entry?.[target]
if (!entry || entry.includes('..') || entry.includes(':') || entry.startsWith('/') || entry.includes('\\')) throw new Error('Wasm 入口路径无效')
const crate = manifest.id
execFileSync('cargo', ['build', '--manifest-path', join(root, 'Cargo.toml'), '-p', crate, '--target', target, '--release', '--locked'], { cwd: root, stdio: 'inherit' })
const buildRoot = process.env.CARGO_TARGET_DIR ? resolve(root, process.env.CARGO_TARGET_DIR) : join(root, 'target')
const module = readFileSync(join(buildRoot, target, 'release', `${crate.replaceAll('-', '_')}.wasm`))
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')
if (!module.subarray(0, 8).equals(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))) throw new Error('入口不是 Wasm 模块')
const output = process.env.AGENT2API_WASM_OUTPUT_DIR ? resolve(root, process.env.AGENT2API_WASM_OUTPUT_DIR) : join(root, 'dist')
mkdirSync(output, { recursive: true })
const name = `${manifest.id}-${manifest.version}-${target}.zip`
const file = join(output, name)
const bytes = zip([
  ['pack.json', Buffer.from(`${JSON.stringify(manifest, null, 2)}\n`)],
  ['wasm.json', permissions],
  [entry, module],
  ...icons,
])
writeFileSync(file, bytes)
writeFileSync(`${file}.sha256`, `${sha256(bytes)}  ${name}\n`)
console.log(`已构建：${file}（${bytes.length} 字节，未签名的本地开发包）`)
