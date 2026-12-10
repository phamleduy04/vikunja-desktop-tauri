// Builds the fetched upstream frontend in .vikunja/frontend and prepares it for the
// desktop app's loopback server.
// The inline window.API_URL script is externalised so the desktop CSP can stay on
// script-src 'self' without a hash.

import {execSync} from 'node:child_process'
import fs from 'node:fs/promises'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const API_URL_SCRIPT_RE = /<script>(?:(?!<\/script>)[\s\S])*window\.API_URL(?:(?!<\/script>)[\s\S])*<\/script>/
const INLINE_SCRIPT_RE = /<script\b((?:"[^"]*"|'[^']*'|[^>"'])*)>/gi

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const frontendDir = path.join(rootDir, '.vikunja', 'frontend')
const sourceDir = path.join(frontendDir, 'dist')
const outputDir = path.join(rootDir, 'frontend-dist')
const indexFilePath = path.join(outputDir, 'index.html')

try {
	await fs.access(path.join(frontendDir, 'package.json'))
} catch {
	console.error(`${frontendDir} is missing. Run \`pnpm frontend:fetch && pnpm frontend:install\` first.`)
	process.exit(1)
}

execSync('pnpm build', {cwd: frontendDir, stdio: 'inherit'})

await fs.rm(outputDir, {recursive: true, force: true})
await fs.cp(sourceDir, outputDir, {recursive: true})

const indexHtml = await fs.readFile(indexFilePath, 'utf8')
if (!API_URL_SCRIPT_RE.test(indexHtml)) {
	throw new Error(`${indexFilePath} has no inline window.API_URL script; the desktop CSP assumes script-src 'self' with no inline scripts`)
}
const rewrittenHtml = indexHtml.replace(API_URL_SCRIPT_RE, '<script src="/api-url.js"></script>')
const remainingInlineScripts = [...rewrittenHtml.matchAll(INLINE_SCRIPT_RE)]
	.filter(([, attrs]) => !/(^|[\s/])src\s*=/i.test(attrs))
if (remainingInlineScripts.length > 0) {
	throw new Error(`${indexFilePath} still has an inline script; the desktop CSP is script-src 'self', which blocks it`)
}
await fs.writeFile(indexFilePath, rewrittenHtml, 'utf8')
await fs.writeFile(path.join(outputDir, 'api-url.js'), "window.API_URL = ''\n", 'utf8')

console.log(`Prepared frontend in ${outputDir}`)
